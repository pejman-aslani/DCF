use bollard::container::{Config, CreateContainerOptions, StartContainerOptions};
use bollard::image::CommitContainerOptions;
use bollard::models::PortBinding;
use bollard::Docker;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct ClonePort {
    pub container_port: String,
    pub current_host_port: Option<String>,
    pub suggested_host_port: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ClonePreview {
    pub source_id: String,
    pub source_name: String,
    pub image: String,
    pub running: bool,
    pub ports: Vec<ClonePort>,
}

#[derive(Debug, Clone)]
pub struct CloneRequest {
    pub source_id: String,
    pub new_name: String,
    pub snapshot: bool,
    pub start_after: bool,
    /// (container port, host port) overrides. An empty host port keeps the
    /// current mapping untouched.
    pub port_overrides: Vec<(String, String)>,
    pub env_overrides: Vec<String>,
    pub volume_overrides: Vec<String>,
    pub group: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CloneOutcome {
    pub container_id: String,
    pub image: String,
    pub snapshot_image: Option<String>,
}

impl ClonePreview {
    /// The default clone name, de-duplicated against existing containers when
    /// possible by the UI layer.
    pub fn default_name(&self) -> String {
        format!("{}-clone", self.source_name)
    }
}

pub async fn preview(docker: &Docker, id: &str) -> Result<ClonePreview, String> {
    let inspect = docker
        .inspect_container(id, None::<bollard::container::InspectContainerOptions>)
        .await
        .map_err(|e| format!("Failed to inspect source container: {e}"))?;

    let source_name = inspect
        .name
        .as_deref()
        .unwrap_or("container")
        .trim_start_matches('/')
        .to_string();

    let used_ports = used_host_ports(docker).await?;
    let mut taken: HashSet<u16> = used_ports;

    let mut ports: Vec<ClonePort> = inspect
        .host_config
        .as_ref()
        .and_then(|h| h.port_bindings.clone())
        .unwrap_or_default()
        .into_iter()
        .map(|(container_port, bindings)| {
            let current = bindings
                .as_ref()
                .and_then(|list| list.first())
                .and_then(|binding| binding.host_port.clone())
                .and_then(|port| port.parse::<u16>().ok())
                .filter(|port| *port > 0);

            let suggested = current.map(|port| {
                let free = next_free_port(port, &taken);
                taken.insert(free);
                free
            });

            ClonePort {
                container_port,
                current_host_port: current.map(|p| p.to_string()),
                suggested_host_port: suggested.map(|p| p.to_string()),
            }
        })
        .collect();
    ports.sort_by(|a, b| a.container_port.cmp(&b.container_port));

    Ok(ClonePreview {
        source_id: inspect.id.unwrap_or_else(|| id.to_string()),
        source_name,
        image: inspect
            .config
            .as_ref()
            .and_then(|c| c.image.clone())
            .or(inspect.image)
            .unwrap_or_else(|| "-".to_string()),
        running: inspect
            .state
            .as_ref()
            .and_then(|s| s.running)
            .unwrap_or(false),
        ports,
    })
}

async fn used_host_ports(docker: &Docker) -> Result<HashSet<u16>, String> {
    let containers = docker
        .list_containers(Some(bollard::container::ListContainersOptions::<String> {
            all: true,
            ..Default::default()
        }))
        .await
        .map_err(|e| format!("Failed to list containers: {e}"))?;

    let mut ports = HashSet::new();
    for container in containers {
        for port in container.ports.unwrap_or_default() {
            if let Some(public) = port.public_port {
                ports.insert(public);
            }
        }
    }
    Ok(ports)
}

fn next_free_port(current: u16, taken: &HashSet<u16>) -> u16 {
    let start = current.saturating_add(1).max(1024);
    (start..=u16::MAX)
        .chain(1024..start)
        .find(|port| !taken.contains(port))
        .unwrap_or(current)
}

/// Validates a Docker container name (`[a-zA-Z0-9][a-zA-Z0-9_.-]*`).
pub fn validate_name(name: &str) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Container name is required".to_string());
    }
    if trimmed.len() > 128 {
        return Err("Container name is too long".to_string());
    }

    let mut chars = trimmed.chars();
    let first_ok = chars
        .next()
        .map(|c| c.is_ascii_alphanumeric())
        .unwrap_or(false);
    let rest_ok = chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'));

    if !first_ok || !rest_ok {
        return Err(
            "Container names may only contain letters, digits, '_', '.', '-' and must start with a letter or digit"
                .to_string(),
        );
    }

    Ok(())
}

pub async fn clone_container(
    docker: &Docker,
    request: &CloneRequest,
) -> Result<CloneOutcome, String> {
    validate_name(&request.new_name)?;

    let inspect = docker
        .inspect_container(
            &request.source_id,
            None::<bollard::container::InspectContainerOptions>,
        )
        .await
        .map_err(|e| format!("Failed to inspect source container: {e}"))?;

    let mut config = Config::<String>::from(
        inspect
            .config
            .clone()
            .ok_or_else(|| "Container has no configuration to clone".to_string())?,
    );

    let mut host_config = inspect.host_config.clone().unwrap_or_default();

    for (container_port, host_port) in &request.port_overrides {
        let host_port = host_port.trim();
        if host_port.is_empty() {
            continue;
        }
        host_port
            .parse::<u16>()
            .map_err(|_| format!("Invalid host port '{host_port}' for {container_port}"))?;

        config
            .exposed_ports
            .get_or_insert_with(HashMap::new)
            .entry(container_port.clone())
            .or_default();

        let bindings = host_config
            .port_bindings
            .get_or_insert_with(HashMap::new)
            .entry(container_port.clone())
            .or_insert_with(|| {
                Some(vec![PortBinding {
                    host_ip: Some("0.0.0.0".to_string()),
                    host_port: None,
                }])
            });

        match bindings {
            Some(list) => {
                if list.is_empty() {
                    list.push(PortBinding {
                        host_ip: Some("0.0.0.0".to_string()),
                        host_port: None,
                    });
                }
                for binding in list {
                    binding.host_port = Some(host_port.to_string());
                }
            }
            None => {
                *bindings = Some(vec![PortBinding {
                    host_ip: Some("0.0.0.0".to_string()),
                    host_port: Some(host_port.to_string()),
                }]);
            }
        }
    }

    config.hostname = Some(request.new_name.clone());
    let endpoint_map:HashMap<String,bollard::models::EndpointSettings>=inspect.network_settings.as_ref().and_then(|settings|settings.networks.as_ref()).map(|networks|networks.keys().filter(|name|name.as_str()!="bridge").map(|name|(name.clone(),bollard::models::EndpointSettings::default())).collect()).unwrap_or_default();
    config.networking_config=if endpoint_map.is_empty(){None}else{Some(bollard::container::NetworkingConfig{endpoints_config:endpoint_map})};
    let mut labels=config.labels.take().unwrap_or_default();
    if let Some(group)=request.group.as_ref().filter(|g|!g.trim().is_empty()) { labels.insert("io.dockforge.group".into(),group.trim().into()); }
    config.labels=Some(labels);
    if !request.env_overrides.is_empty() {
        let mut env=config.env.take().unwrap_or_default();
        for entry in &request.env_overrides { if let Some((key,_))=entry.split_once('=') { env.retain(|existing|!existing.starts_with(&format!("{key}="))); env.push(entry.clone()); } }
        config.env=Some(env);
    }
    for bind in &request.volume_overrides { if !bind.trim().is_empty() { host_config.binds.get_or_insert_with(Vec::new).push(bind.trim().into()); } }
    config.host_config = Some(host_config);

    let snapshot_image = if request.snapshot {
        let image = snapshot_image(docker, &request.source_id, &request.new_name).await?;
        config.image = Some(image.clone());
        Some(image)
    } else {
        None
    };

    let created = docker
        .create_container(
            Some(CreateContainerOptions {
                name: request.new_name.clone(),
                platform: None,
            }),
            config,
        )
        .await
        .map_err(|e| format!("Failed to create cloned container: {e}"))?;

    if request.start_after {
        docker
            .start_container(&created.id, None::<StartContainerOptions<String>>)
            .await
            .map_err(|e| format!("Clone created but failed to start: {e}"))?;
    }

    Ok(CloneOutcome {
        container_id: created.id,
        image: snapshot_image
            .clone()
            .or_else(|| inspect.config.and_then(|c| c.image))
            .unwrap_or_else(|| "-".to_string()),
        snapshot_image,
    })
}

pub async fn clone_multiple(docker:&Docker, base:&CloneRequest, replicas:usize)->Result<Vec<CloneOutcome>,String> {
    let replicas=replicas.clamp(1,20);
    if replicas==1 { return clone_container(docker,base).await.map(|item|vec![item]); }
    let mut created=Vec::new();
    for index in 1..=replicas {
        let mut request=base.clone();
        request.new_name=format!("{}-{index}",base.new_name);
        if index>1 {
            let suggested=preview(docker,&base.source_id).await?;
            request.port_overrides=suggested.ports.iter().filter_map(|port|port.suggested_host_port.as_ref().map(|host|(port.container_port.clone(),host.clone()))).collect();
        }
        match clone_container(docker,&request).await { Ok(result)=>created.push(result), Err(error)=>{for item in &created {let _=docker.remove_container(&item.container_id,Some(bollard::container::RemoveContainerOptions{force:true,..Default::default()})).await;} return Err(format!("Replica {index} failed; removed {} earlier replica(s): {error}",created.len()));} }
    }
    Ok(created)
}

pub async fn fast_swap(docker:&Docker, request:&CloneRequest)->Result<CloneOutcome,String> {
    let inspect=docker.inspect_container(&request.source_id,None::<bollard::container::InspectContainerOptions>).await.map_err(|e|format!("Could not inspect original container: {e}"))?;
    let old_name=inspect.name.unwrap_or_default().trim_start_matches('/').to_string();
    let was_running=inspect.state.as_ref().and_then(|state|state.running).unwrap_or(false);
    let mut replacement=request.clone(); replacement.new_name=format!("{old_name}-dockforge-swap"); replacement.start_after=false;
    let outcome=clone_container(docker,&replacement).await?;
    if was_running { if let Err(error)=docker.stop_container(&request.source_id,None).await {let _=docker.remove_container(&outcome.container_id,None).await;return Err(format!("Could not stop original; replacement was removed: {error}"));} }
    if let Err(error)=docker.start_container(&outcome.container_id,None::<StartContainerOptions<String>>).await {
        if was_running {let _=docker.start_container(&request.source_id,None::<StartContainerOptions<String>>).await;}
        let _=docker.remove_container(&outcome.container_id,None).await;
        return Err(format!("Replacement failed to start; original restart was attempted: {error}"));
    }
    if let Err(error)=docker.remove_container(&request.source_id,None).await {
        let _=docker.stop_container(&outcome.container_id,None).await; let _=docker.remove_container(&outcome.container_id,None).await;
        if was_running {let _=docker.start_container(&request.source_id,None::<StartContainerOptions<String>>).await;}
        return Err(format!("Original could not be removed; replacement rolled back: {error}"));
    }
    docker.rename_container(&outcome.container_id,bollard::container::RenameContainerOptions{name:old_name.clone()}).await.map_err(|e|format!("Replacement is running as {} but rename failed: {e}",replacement.new_name))?;
    Ok(outcome)
}

pub async fn snapshot_image(docker: &Docker, container_id: &str, name: &str) -> Result<String, String> {
    let repo = format!("dockforge/snapshot-{}", sanitize_repo(name));
    let tag = chrono::Utc::now().format("%Y%m%d%H%M%S").to_string();

    docker
        .commit_container(
            CommitContainerOptions {
                container: container_id.to_string(),
                repo: repo.clone(),
                tag: tag.clone(),
                comment: "DockForge snapshot clone".to_string(),
                author: "DockForge".to_string(),
                pause: true,
                changes: None,
            },
            Config::<String>::default(),
        )
        .await
        .map_err(|e| format!("Failed to commit container snapshot: {e}"))?;

    Ok(format!("{repo}:{tag}"))
}

pub(crate) fn sanitize_repo(value: &str) -> String {
    let mut out: String = value
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect();

    out = out.trim_matches(|c| matches!(c, '_' | '.' | '-')).to_string();
    if out.is_empty() {
        out = "container".to_string();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_next_port_skipping_taken() {
        let mut taken = HashSet::new();
        taken.insert(8081);
        taken.insert(8082);
        assert_eq!(next_free_port(8080, &taken), 8083);
    }

    #[test]
    fn port_suggestions_avoid_privileged_range() {
        let taken = HashSet::new();
        assert_eq!(next_free_port(80, &taken), 1024);
    }

    #[test]
    fn validates_container_names() {
        assert!(validate_name("web-clone").is_ok());
        assert!(validate_name("web_clone.2").is_ok());
        assert!(validate_name("").is_err());
        assert!(validate_name("-web").is_err());
        assert!(validate_name("web clone").is_err());
        assert!(validate_name("web/clone").is_err());
    }

    #[test]
    fn sanitizes_repository_names() {
        assert_eq!(sanitize_repo("My_Container 1"), "my_container-1");
        assert_eq!(sanitize_repo("---"), "container");
    }
}
