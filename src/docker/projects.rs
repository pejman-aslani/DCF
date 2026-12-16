use bollard::container::{Config, CreateContainerOptions, StartContainerOptions};
use bollard::image::BuildImageOptions;
use bollard::models::{HostConfig, PortBinding};
use bollard::Docker;
use bytes::Bytes;
use futures_util::StreamExt;
use iced::futures::{SinkExt, channel::mpsc, stream::Stream};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tar::Builder;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectLanguage { Dockerfile, Rust, Node, Python, Go, Unknown }

impl ProjectLanguage {
    pub fn label(self) -> &'static str { match self { Self::Dockerfile => "Dockerfile", Self::Rust => "Rust", Self::Node => "Node.js", Self::Python => "Python", Self::Go => "Go", Self::Unknown => "Unknown" } }
}

pub fn detect_project(path: &Path) -> (ProjectLanguage, String) {
    if path.join("Dockerfile").is_file() { return (ProjectLanguage::Dockerfile, "Dockerfile".into()); }
    if path.join("Cargo.toml").is_file() { return (ProjectLanguage::Rust, "Dockerfile".into()); }
    if path.join("package.json").is_file() { return (ProjectLanguage::Node, "Dockerfile".into()); }
    if path.join("requirements.txt").is_file() || path.join("pyproject.toml").is_file() { return (ProjectLanguage::Python, "Dockerfile".into()); }
    if path.join("go.mod").is_file() { return (ProjectLanguage::Go, "Dockerfile".into()); }
    (ProjectLanguage::Unknown, "Dockerfile".into())
}

pub fn suggested_dockerfile(language: ProjectLanguage) -> &'static str {
    match language {
        ProjectLanguage::Rust => "FROM rust:1-slim\nWORKDIR /app\nCOPY . .\nRUN cargo build --release\nCMD [\"sh\", \"-c\", \"find target/release -maxdepth 1 -type f -executable | head -n1 | xargs -r\"]\n",
        ProjectLanguage::Node => "FROM node:22-alpine\nWORKDIR /app\nCOPY package*.json ./\nRUN npm ci --omit=dev\nCOPY . .\nCMD [\"npm\", \"start\"]\n",
        ProjectLanguage::Python => "FROM python:3.13-slim\nWORKDIR /app\nCOPY requirements.txt* pyproject.toml* ./\nRUN if [ -f requirements.txt ]; then pip install --no-cache-dir -r requirements.txt; fi\nCOPY . .\nCMD [\"python\", \"main.py\"]\n",
        ProjectLanguage::Go => "FROM golang:1.24-alpine AS build\nWORKDIR /src\nCOPY . .\nRUN go build -o /app .\nFROM alpine:3.21\nCOPY --from=build /app /app\nENTRYPOINT [\"/app\"]\n",
        _ => "FROM alpine:3.21\nWORKDIR /app\nCOPY . .\nCMD [\"sh\"]\n",
    }
}

pub fn ensure_dockerfile(project: &Path, dockerfile: &str, language: ProjectLanguage) -> Result<(), String> {
    let path = project.join(dockerfile);
    if path.is_file() { return Ok(()); }
    if dockerfile != "Dockerfile" { return Err(format!("Dockerfile not found: {}", path.display())); }
    std::fs::write(&path, suggested_dockerfile(language)).map_err(|e| format!("Could not create Dockerfile: {e}"))
}

fn append_dir(builder: &mut Builder<Vec<u8>>, root: &Path, current: &Path) -> Result<(), String> {
    for entry in std::fs::read_dir(current).map_err(|e| format!("Cannot read {}: {e}", current.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let name = entry.file_name();
        if name == ".git" || name == "target" || name == "node_modules" || name == ".docker" { continue; }
        let rel = path.strip_prefix(root).map_err(|e| e.to_string())?;
        let rel = PathBuf::from("context").join(rel);
        let meta = std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
        if meta.file_type().is_symlink() { continue; }
        if meta.is_dir() { builder.append_dir(&rel, &path).map_err(|e| e.to_string())?; append_dir(builder, root, &path)?; }
        else if meta.is_file() { builder.append_path_with_name(&path, &rel).map_err(|e| e.to_string())?; }
    }
    Ok(())
}

pub fn make_context(project: &Path, dockerfile: &str) -> Result<Bytes, String> {
    let root = project.canonicalize().map_err(|e| format!("Invalid project path: {e}"))?;
    if !root.is_dir() { return Err("Project path must be a directory.".into()); }
    let dockerfile_path = root.join(dockerfile);
    if !dockerfile_path.is_file() { return Err(format!("Dockerfile not found: {}", dockerfile_path.display())); }
    let mut builder = Builder::new(Vec::new());
    builder.append_path_with_name(&dockerfile_path, "context/Dockerfile").map_err(|e| e.to_string())?;
    append_dir(&mut builder, &root, &root)?;
    let bytes = builder.into_inner().map_err(|e| e.to_string())?;
    Ok(Bytes::from(bytes))
}

#[derive(Debug, Clone)]
pub enum BuildEvent { Log(String), Done(String), Error(String) }

pub fn build_stream(docker: Docker, project: PathBuf, dockerfile: String, tag: String, args: HashMap<String, String>) -> impl Stream<Item = BuildEvent> + Send + 'static {
    iced::stream::channel(64, move |mut output: mpsc::Sender<BuildEvent>| async move {
        let context = match tokio::task::spawn_blocking({ let project=project.clone(); let dockerfile=dockerfile.clone(); move || make_context(&project, &dockerfile) }).await {
            Ok(Ok(bytes)) => bytes,
            Ok(Err(e)) => { let _=output.send(BuildEvent::Error(e)).await; return; },
            Err(e) => { let _=output.send(BuildEvent::Error(e.to_string())).await; return; },
        };
        let opts = BuildImageOptions::<String> { dockerfile: "context/Dockerfile".into(), t: tag.clone(), rm: true, buildargs: args, ..Default::default() };
        let mut stream = docker.build_image(opts, None, Some(context));
        while let Some(item) = stream.next().await {
            match item {
                Ok(info) => {
                    if let Some(err) = info.error { let _=output.send(BuildEvent::Error(err)).await; return; }
                    if let Some(line) = info.stream.or(info.status) { let line=line.trim().to_string(); if !line.is_empty() && output.send(BuildEvent::Log(line)).await.is_err() { return; } }
                }
                Err(e) => { let _=output.send(BuildEvent::Error(format!("Image build failed: {e}"))).await; return; }
            }
        }
        let _=output.send(BuildEvent::Done(tag)).await;
    })
}

pub fn parse_lines(value: &str) -> Vec<String> { value.lines().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect() }

/// Default image tag used when a source binding does not declare one.
pub fn default_image(container_name: &str) -> String {
    format!("dockforge/{}:latest", crate::docker::clone::sanitize_repo(container_name))
}

/// Resolves the source binding for a container. Explicit bindings saved in the
/// workspace configuration win; otherwise PROGRAM labels written at build time
/// are used so existing containers keep working without reconfiguration.
pub fn resolve_source(
    container: &crate::docker::containers::ContainerInfo,
    bindings: &HashMap<String, crate::config::SourceBinding>,
    host_id: &str,
) -> Option<crate::config::SourceBinding> {
    let key = format!("{host_id}:{}", container.name);
    if let Some(binding) = bindings.get(&key)
        && !binding.path.trim().is_empty()
    {
        return Some(binding.clone());
    }
    // Build-time labels are only authoritative for DockForge PROGRAM
    // containers. Other containers keep their source exclusively in the saved
    // workspace binding so removing a link actually detaches it.
    if !container.is_program {
        return None;
    }
    let path = container.source_path.clone()?;
    Some(crate::config::SourceBinding {
        path,
        dockerfile: container
            .source_dockerfile
            .clone()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "Dockerfile".to_string()),
        build_args: container.source_build_args.clone().unwrap_or_default(),
        image: container
            .source_image
            .clone()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| default_image(&container.name)),
    })
}

/// Lightweight deterministic fingerprint for source directories used by watch mode.
pub fn fingerprint(project: &Path) -> Result<u64, String> {
    fn walk(path: &Path, state: &mut u64) -> Result<(), String> {
        let mut entries = std::fs::read_dir(path).map_err(|e| format!("Cannot watch {}: {e}", path.display()))?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let name = entry.file_name();
            if matches!(name.to_str(), Some(".git" | "target" | "node_modules" | ".docker")) { continue; }
            for byte in name.to_string_lossy().bytes() { *state = (*state ^ byte as u64).wrapping_mul(1099511628211); }
            let path = entry.path();
            let metadata = std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
            if metadata.file_type().is_symlink() { continue; }
            if metadata.is_dir() { walk(&path, state)?; }
            else if metadata.is_file() {
                *state = (*state ^ metadata.len()).wrapping_mul(1099511628211);
                *state = (*state ^ metadata.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos() as u64).unwrap_or(0)).wrapping_mul(1099511628211);
            }
        }
        Ok(())
    }
    let mut state = 14695981039346656037u64;
    walk(project, &mut state)?;
    Ok(state)
}

pub async fn create_program(docker: &Docker, image: &str, name: &str, project: &Path, dockerfile: &str, build_args: &str, watch: bool, ports: &str, volumes: &str, env: &str) -> Result<String, String> {
    let mut exposed_ports = HashMap::new();
    let mut bindings: HashMap<String, Option<Vec<PortBinding>>> = HashMap::new();
    for mapping in parse_lines(ports).into_iter().flat_map(|s| s.split(',').map(str::to_string).collect::<Vec<_>>()) {
        let (host, container) = mapping.split_once(':').ok_or_else(|| format!("Invalid port mapping '{mapping}', expected host:container"))?;
        let key = format!("{}/tcp", container.trim());
        exposed_ports.insert(key.clone(), HashMap::new());
        bindings.insert(key, Some(vec![PortBinding { host_ip: None, host_port: Some(host.trim().to_string()) }]));
    }
    let labels = HashMap::from([
        ("io.dockforge.kind".to_string(), "PROGRAM".to_string()),
        ("io.dockforge.project_path".to_string(), project.to_string_lossy().to_string()),
        ("io.dockforge.dockerfile_path".to_string(), dockerfile.to_string()),
        ("io.dockforge.build_args".to_string(), build_args.to_string()),
        ("io.dockforge.watch_mode".to_string(), watch.to_string()),
        ("io.dockforge.image_tag".to_string(), image.to_string()),
    ]);
    let binds: Vec<String> = parse_lines(volumes).into_iter().flat_map(|s| s.split(',').map(str::to_string).collect::<Vec<_>>()).collect();
    let config = Config::<String> { image: Some(image.into()), env: Some(parse_lines(env)), labels: Some(labels), exposed_ports: if exposed_ports.is_empty() { None } else { Some(exposed_ports) }, host_config: Some(HostConfig { port_bindings: if bindings.is_empty() { None } else { Some(bindings) }, binds: if binds.is_empty() { None } else { Some(binds) }, ..Default::default() }), ..Default::default() };
    let created = docker.create_container(Some(CreateContainerOptions { name, platform: None }), config).await.map_err(|e| format!("Container create failed: {e}"))?;
    if let Err(e) = docker.start_container(&created.id, None::<StartContainerOptions<String>>).await { let _ = docker.remove_container(&created.id, None).await; return Err(format!("Container created but failed to start: {e}")); }
    Ok(created.id)
}

pub async fn recreate_program(docker: &Docker, old_id: &str, image: &str, project_path: &str, dockerfile: &str, build_args: &str) -> Result<String, String> {
    let inspected = docker.inspect_container(old_id, None).await.map_err(|e| format!("Could not inspect PROGRAM container: {e}"))?;
    let was_running = inspected
        .state
        .as_ref()
        .and_then(|state| state.running)
        .unwrap_or(false);
    let old_name = inspected.name.clone().unwrap_or_default().trim_start_matches('/').to_string();
    if old_name.is_empty() { return Err("PROGRAM container has no name.".into()); }
    let mut config: Config<String> = serde_json::from_value(serde_json::to_value(inspected.config.unwrap_or_default()).map_err(|e| e.to_string())?).map_err(|e| format!("Cannot preserve container configuration: {e}"))?;
    config.image = Some(image.to_string());
    let mut labels=config.labels.take().unwrap_or_default();
    labels.insert("io.dockforge.project_path".into(),project_path.into());
    labels.insert("io.dockforge.dockerfile_path".into(),dockerfile.into());
    labels.insert("io.dockforge.build_args".into(),build_args.into());
    labels.insert("io.dockforge.image_tag".into(),image.into());
    config.labels=Some(labels);
    if let Some(network_settings)=inspected.network_settings.as_ref() {
        if let Ok(value)=serde_json::to_value(network_settings) {
            if let Some(networks)=value.get("Networks") {
                if let Ok(endpoints)=serde_json::from_value::<HashMap<String,bollard::models::EndpointSettings>>(networks.clone()) {
                    config.networking_config=Some(bollard::container::NetworkingConfig { endpoints_config:endpoints });
                }
            }
        }
    }
    let host_config: Option<HostConfig> = inspected.host_config.map(|v| serde_json::from_value(serde_json::to_value(v).unwrap_or_default()).unwrap_or_default());
    config.host_config = host_config;
    let temp_name = format!("{old_name}-dockforge-rebuild");
    let new = docker.create_container(Some(CreateContainerOptions { name: temp_name.as_str(), platform: None }), config).await.map_err(|e| format!("Could not create replacement: {e}"))?;
    if was_running && let Err(e) = docker.stop_container(old_id, None).await {
        let _=docker.remove_container(&new.id, None).await;
        return Err(format!("Original could not stop; replacement removed: {e}"));
    }
    if let Err(e) = docker.start_container(&new.id, None::<StartContainerOptions<String>>).await {
        let _=docker.start_container(old_id, None::<StartContainerOptions<String>>).await;
        let _=docker.remove_container(&new.id, None).await;
        return Err(format!("Replacement failed to start; original restart was attempted: {e}"));
    }
    if let Err(e) = docker.remove_container(old_id, None).await {
        let _=docker.stop_container(&new.id, None).await;
        let _=docker.remove_container(&new.id, None).await;
        return Err(format!("Could not remove original; replacement rolled back: {e}"));
    }
    if let Err(e) = docker.rename_container(&new.id, bollard::container::RenameContainerOptions { name: old_name.clone() }).await {
        return Err(format!("Replacement is running as {temp_name}, but could not restore the original name: {e}"));
    }
    Ok(new.id)
}

#[derive(Debug, Clone)]
pub struct ProgramSpec { pub id:String, pub name:String, pub path:String, pub dockerfile:String, pub args:String, pub image:String, pub watch:bool }

pub async fn program_spec(docker: &Docker, id: &str) -> Result<ProgramSpec,String> {
    let inspected=docker.inspect_container(id,None).await.map_err(|e|format!("Could not inspect container: {e}"))?;
    let labels=inspected.config.and_then(|c|c.labels).unwrap_or_default();
    if labels.get("io.dockforge.kind").map(String::as_str)!=Some("PROGRAM") { return Err("This container is not a DockForge PROGRAM container.".into()); }
    let name=inspected.name.unwrap_or_default().trim_start_matches('/').to_string();
    Ok(ProgramSpec { id:id.to_string(), name, path:labels.get("io.dockforge.project_path").cloned().unwrap_or_default(), dockerfile:labels.get("io.dockforge.dockerfile_path").cloned().unwrap_or_else(||"Dockerfile".into()), args:labels.get("io.dockforge.build_args").cloned().unwrap_or_default(), image:labels.get("io.dockforge.image_tag").cloned().unwrap_or_default(), watch:labels.get("io.dockforge.watch_mode").map(String::as_str)==Some("true") })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SourceBinding;
    use crate::docker::containers::{ContainerInfo, ContainerState, Health};

    fn container(name: &str, program: bool) -> ContainerInfo {
        ContainerInfo {
            id: format!("{name}-id"),
            name: name.to_string(),
            image: "demo:latest".to_string(),
            command: String::new(),
            state: ContainerState::Running,
            status: "Up".to_string(),
            health: Health::None,
            ports: Vec::new(),
            is_program: program,
            source_path: program.then(|| "/srv/program".to_string()),
            source_dockerfile: program.then(|| "Dockerfile.dev".to_string()),
            source_build_args: program.then(|| "MODE=dev".to_string()),
            source_image: program.then(|| "dockforge/program:latest".to_string()),
            group: None,
        }
    }

    #[test] fn detects_project_types() { let p=std::env::temp_dir().join(format!("dockforge-detect-{}", std::process::id())); let _=std::fs::create_dir_all(&p); std::fs::write(p.join("package.json"), "{}").unwrap(); assert_eq!(detect_project(&p).0, ProjectLanguage::Node); let _=std::fs::remove_dir_all(p); }
    #[test] fn suggestions_are_dockerfiles() { for l in [ProjectLanguage::Rust,ProjectLanguage::Node,ProjectLanguage::Python,ProjectLanguage::Go] { assert!(suggested_dockerfile(l).starts_with("FROM ")); } }

    #[test] fn explicit_source_binding_wins_over_labels() {
        let mut bindings = HashMap::new();
        bindings.insert("local:api".to_string(), SourceBinding { path: "/srv/api".into(), dockerfile: "Dockerfile".into(), build_args: String::new(), image: "dockforge/api:latest".into() });
        let source = resolve_source(&container("api", true), &bindings, "local").unwrap();
        assert_eq!(source.path, "/srv/api");
        assert_eq!(source.image, "dockforge/api:latest");
    }

    #[test] fn program_labels_are_a_fallback_source() {
        let source = resolve_source(&container("worker", true), &HashMap::new(), "local").unwrap();
        assert_eq!(source.path, "/srv/program");
        assert_eq!(source.dockerfile, "Dockerfile.dev");
        assert_eq!(source.build_args, "MODE=dev");
    }

    #[test] fn regular_containers_need_an_explicit_binding() {
        assert!(resolve_source(&container("plain", false), &HashMap::new(), "local").is_none());
    }

    #[tokio::test]
    #[ignore = "requires a local Docker daemon with busybox:latest"]
    async fn upgrade_recreates_generic_container() {
        use bollard::container::{CreateContainerOptions, StartContainerOptions};

        let docker = Docker::connect_with_local_defaults().unwrap();
        let dir = std::env::temp_dir().join(format!("dockforge-upgrade-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("Dockerfile"),
            "FROM busybox:latest\nRUN echo v1 > /version\nCMD [\"sh\", \"-c\", \"cat /version; sleep 300\"]\n",
        )
        .unwrap();
        let tag = format!("dockforge/upgrade-test-{}:latest", std::process::id());
        let context = make_context(&dir, "Dockerfile").unwrap();
        let options = BuildImageOptions::<String> {
            dockerfile: "context/Dockerfile".into(),
            t: tag.clone(),
            rm: true,
            ..Default::default()
        };
        let mut stream = docker.build_image(options, None, Some(context));
        while let Some(item) = stream.next().await {
            let info = item.unwrap();
            assert!(info.error.is_none(), "build failed: {:?}", info.error);
        }

        let name = format!("dockforge-upgrade-test-{}", std::process::id());
        let config = Config::<String> {
            image: Some(tag.clone()),
            cmd: Some(vec!["sh".into(), "-c".into(), "cat /version; sleep 300".into()]),
            labels: Some(HashMap::from([("dockforge.test".to_string(), "keep".to_string())])),
            ..Default::default()
        };
        let created = docker
            .create_container(Some(CreateContainerOptions { name: name.as_str(), platform: None }), config)
            .await
            .unwrap();
        docker
            .start_container(&created.id, None::<StartContainerOptions<String>>)
            .await
            .unwrap();

        let new_id = recreate_program(&docker, &created.id, &tag, &dir.display().to_string(), "Dockerfile", "")
            .await
            .unwrap();
        let inspected = docker.inspect_container(&new_id, None).await.unwrap();
        assert_eq!(inspected.name.as_deref(), Some(format!("/{name}").as_str()));
        assert!(inspected.state.as_ref().and_then(|state| state.running).unwrap_or(false));
        let labels = inspected.config.and_then(|config| config.labels).unwrap_or_default();
        assert_eq!(labels.get("dockforge.test").map(String::as_str), Some("keep"));
        assert_eq!(labels.get("io.dockforge.project_path").map(String::as_str), Some(dir.display().to_string().as_str()));

        let _ = docker
            .remove_container(
                &new_id,
                Some(bollard::container::RemoveContainerOptions {
                    force: true,
                    ..Default::default()
                }),
            )
            .await;
        let _ = docker.remove_image(&tag, None, None).await;
        let _ = std::fs::remove_dir_all(&dir);
    }
}
