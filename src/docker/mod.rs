pub mod backup;
pub mod audit;
pub mod client;
pub mod clone;
pub mod containers;
pub mod events;
pub mod devtools;
pub mod exec;
pub mod images;
pub mod logs;
pub mod networks;
pub mod projects;
pub mod ssh_tunnel;
pub mod stats;
pub mod volumes;

#[cfg(test)]
mod live_tests {
    use super::*;
    use crate::docker::client::DockerConnection;
    use crate::docker::containers::{ContainerOp, RestartPolicyKind};
    use crate::docker::exec::ExecEvent;
    use crate::docker::logs::{LogEvent, LogSettings, LogTail};
    use crate::docker::networks::{ConnectSpec, NetworkSpec};
    use crate::config::HostProfile;
    use bollard::container::{Config, CreateContainerOptions, RemoveContainerOptions};
    use bollard::image::RemoveImageOptions;
    use bollard::Docker;
    use iced::futures::StreamExt;
    use std::time::Duration;

    async fn remove_by_name(docker: &Docker, prefix: &str) {
        let options = bollard::container::ListContainersOptions::<String> {
            all: true,
            ..Default::default()
        };
        if let Ok(list) = docker.list_containers(Some(options)).await {
            for summary in list {
                let name = summary
                    .names
                    .and_then(|names| names.into_iter().next())
                    .unwrap_or_default()
                    .trim_start_matches('/')
                    .to_string();
                if name.starts_with(prefix)
                    && let Some(id) = summary.id
                {
                    let _ = docker
                        .remove_container(
                            &id,
                            Some(RemoveContainerOptions {
                                force: true,
                                v: false,
                                link: false,
                            }),
                        )
                        .await;
                }
            }
        }
    }

    #[tokio::test]
    #[ignore = "requires a local Docker daemon with busybox:latest"]
    async fn live_docker_workflow() {
        let connection = DockerConnection::connect(&HostProfile::local_default())
            .await
            .expect("connect to local Docker");
        let docker = connection.docker.clone();
        let suffix = uuid::Uuid::new_v4().simple().to_string();
        let short = &suffix[..8];
        let prefix = format!("dockforge-live-{short}");
        let container_name = format!("{prefix}-main");
        let clone_name = format!("{prefix}-clone");
        let volume_name = format!("{prefix}-vol");
        let network_name = format!("{prefix}-net");
        let work_dir = std::env::temp_dir().join(&prefix);

        // Images: list contains the local busybox image.
        let images = images::list(&docker).await.expect("list images");
        assert!(images.iter().any(|image| !image.is_dangling()));
        assert!(
            images
                .iter()
                .any(|image| image.tags.iter().any(|tag| tag.starts_with("busybox"))),
            "busybox:latest must exist locally for this live test"
        );

        // Create a test container (stopped) from busybox.
        let config = Config::<String> {
            image: Some("busybox:latest".to_string()),
            cmd: Some(vec![
                "sh".to_string(),
                "-c".to_string(),
                "echo dockforge-live-ready; sleep 120".to_string(),
            ]),
            ..Default::default()
        };
        let created = docker
            .create_container(
                Some(CreateContainerOptions {
                    name: container_name.clone(),
                    platform: None,
                }),
                config,
            )
            .await
            .expect("create live test container");
        let id = created.id.clone();
        let mut backup_image_tag: Option<String> = None;

        let result: Result<(), String> = async {
            // Containers: list + start.
            let listed = containers::list(&docker).await?;
            let info = listed
                .iter()
                .find(|c| c.name == container_name)
                .ok_or_else(|| "created container not listed".to_string())?;
            assert!(!info.state.is_active());
            containers::perform(&docker, &id, ContainerOp::Start).await?;

            // Logs: live stream delivers startup output.
            let mut log_stream = std::pin::pin!(logs::stream(
                docker.clone(),
                id.clone(),
                LogSettings {
                    tail: LogTail::Lines100,
                    timestamps: false,
                },
            ));
            let mut seen_ready = false;
            let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
            while !seen_ready {
                let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
                if remaining.is_zero() {
                    break;
                }
                match tokio::time::timeout(Duration::from_secs(2), log_stream.next()).await {
                    Ok(Some(tagged)) => {
                        if let LogEvent::Lines(lines) = tagged.event {
                            if lines
                                .iter()
                                .any(|line| line.plain.contains("dockforge-live-ready"))
                            {
                                seen_ready = true;
                            }
                        }
                    }
                    Ok(None) => break,
                    Err(_) => {}
                }
            }
            assert!(seen_ready, "did not receive startup log line");

            // Exec: run a command inside the container and capture output + exit code.
            let mut exec_stream = std::pin::pin!(exec::run(
                docker.clone(),
                id.clone(),
                "echo exec-ok".to_string()
            ));
            let mut exec_output = String::new();
            let mut exit_code = None;
            while let Some(event) = exec_stream.next().await {
                match event {
                    ExecEvent::Output(chunk) => exec_output.push_str(&chunk),
                    ExecEvent::Finished { exit_code: code } => {
                        exit_code = code;
                        break;
                    }
                    ExecEvent::Error(err) => panic!("exec failed: {err}"),
                }
            }
            assert!(exec_output.contains("exec-ok"), "exec output was: {exec_output}");
            assert_eq!(exit_code, Some(0));

            // Restart policy: live update and read back.
            containers::update_restart_policy(&docker, &id, RestartPolicyKind::OnFailure, 3)
                .await?;
            let detail = containers::inspect(&docker, &id).await?;
            assert_eq!(detail.restart.kind, RestartPolicyKind::OnFailure);
            assert_eq!(detail.restart.maximum_retry_count, 3);

            // Clone (clean clone, errors propagate from clone engine).
            let outcome = clone::clone_container(
                &docker,
                &clone::CloneRequest {
                    source_id: id.clone(),
                    new_name: clone_name.clone(),
                    snapshot: false,
                    start_after: false,
                    port_overrides: Vec::new(),
                    env_overrides: Vec::new(),
                    volume_overrides: Vec::new(),
                    group: None,
                },
            )
            .await?;
            let after_clone = containers::list(&docker).await?;
            assert!(after_clone.iter().any(|c| c.id == outcome.container_id));

            // Backup + restore.
            let report = backup::full_backup(&docker, &id, false, &work_dir).await?;
            assert!(report.path.exists(), "backup archive was not written");
            let manifest = backup::read_manifest(&report.path)?;
            backup_image_tag = Some(manifest.image_tag.clone());
            let restored = backup::restore(&docker, &report.path).await?;
            let after_restore = containers::list(&docker).await?;
            assert!(after_restore.iter().any(|c| c.id == restored.container_id));

            // Volumes: create, list, archive, remove.
            volumes::create(&docker, &volume_name, "local").await?;
            let volume_list = volumes::list(&docker).await?;
            assert!(volume_list.iter().any(|v| v.name == volume_name));
            let archive = volumes::backup(&docker, &volume_name, &work_dir).await?;
            assert!(archive.exists(), "volume archive was not written");
            volumes::remove(&docker, &volume_name, false).await?;

            // Networks: create, connect with static IP + alias, disconnect, remove.
            let network_id = networks::create(
                &docker,
                &NetworkSpec {
                    name: network_name.clone(),
                    driver: "bridge".to_string(),
                    subnet: "172.31.250.0/24".to_string(),
                    gateway: String::new(),
                    ip_range: String::new(),
                    ipv6: false,
                    internal: false,
                    attachable: false,
                },
            )
            .await?;
            let network_list = networks::list(&docker).await?;
            let network = network_list
                .iter()
                .find(|n| n.name == network_name)
                .ok_or_else(|| "created network not listed".to_string())?;
            assert!(network.subnet.contains("172.31.250.0/24"));
            networks::connect(
                &docker,
                &ConnectSpec {
                    network_id: network_id.clone(),
                    container: container_name.clone(),
                    ipv4: "172.31.250.10".to_string(),
                    aliases: "live-alias".to_string(),
                },
            )
            .await?;
            let connected = networks::list(&docker).await?;
            let network = connected
                .iter()
                .find(|n| n.name == network_name)
                .ok_or_else(|| "network disappeared".to_string())?;
            let member = network
                .members
                .iter()
                .find(|m| m.name == container_name)
                .ok_or_else(|| "container not connected to network".to_string())?;
            assert!(
                member.ipv4.starts_with("172.31.250.10"),
                "unexpected member IP: {}",
                member.ipv4
            );
            networks::disconnect(&docker, &network_id, &container_name, false).await?;
            networks::remove(&docker, &network_id).await?;

            Ok(())
        }
        .await;

        // Cleanup: remove only objects created by this test.
        remove_by_name(&docker, &prefix).await;
        let _ = volumes::remove(&docker, &volume_name, true).await;
        let _ = networks::remove(&docker, &network_name).await;
        if let Some(tag) = backup_image_tag.as_deref() {
            let _ = docker
                .remove_image(
                    tag,
                    Some(RemoveImageOptions {
                        force: true,
                        noprune: false,
                    }),
                    None,
                )
                .await;
        }
        let _ = std::fs::remove_dir_all(&work_dir);

        result.expect("live Docker workflow failed");
    }
}
