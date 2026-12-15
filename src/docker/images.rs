use bollard::container::{
    Config, CreateContainerOptions, StartContainerOptions,
};
use bollard::models::{HostConfig, PortBinding};
use bollard::image::{
    CreateImageOptions, ListImagesOptions, PruneImagesOptions, RemoveImageOptions,
};
use bollard::Docker;
use iced::futures::SinkExt;
use iced::futures::StreamExt;
use iced::futures::channel::mpsc;
use iced::futures::stream::Stream;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct ImageInfo {
    pub id: String,
    pub tags: Vec<String>,
    pub size: i64,
    pub created: i64,
    pub containers: i64,
}

impl ImageInfo {
    pub fn short_id(&self) -> &str {
        self.id
            .strip_prefix("sha256:")
            .unwrap_or(&self.id)
            .get(..12)
            .unwrap_or_else(|| self.id.get(..12).unwrap_or(&self.id))
    }

    /// Primary reference used for tags and image actions (tag when available).
    pub fn reference(&self) -> String {
        self.tags
            .iter()
            .find(|tag| !tag.ends_with(":<none>"))
            .cloned()
            .unwrap_or_else(|| self.id.clone())
    }

    pub fn is_dangling(&self) -> bool {
        self.tags.is_empty() || self.tags.iter().all(|tag| tag.ends_with(":<none>"))
    }
}

#[derive(Debug, Clone)]
pub enum PullEvent {
    Progress { status: String, progress: String },
    Done,
    Error(String),
}

pub async fn list(docker: &Docker) -> Result<Vec<ImageInfo>, String> {
    let options = ListImagesOptions::<String> {
        all: false,
        filters: HashMap::new(),
        digests: false,
    };

    let images = docker
        .list_images(Some(options))
        .await
        .map_err(|e| format!("Failed to list images: {e}"))?;

    let mut result: Vec<ImageInfo> = images
        .into_iter()
        .map(|image| ImageInfo {
            id: image.id,
            tags: image.repo_tags,
            size: image.size,
            created: image.created,
            containers: image.containers,
        })
        .collect();

    result.sort_by(|a, b| a.reference().cmp(&b.reference()));
    Ok(result)
}

pub async fn remove(docker: &Docker, image: &str, force: bool) -> Result<(), String> {
    docker
        .remove_image(
            image,
            Some(RemoveImageOptions {
                force,
                noprune: false,
            }),
            None,
        )
        .await
        .map(|_| ())
        .map_err(|e| format!("Failed to remove image: {e}"))
}

pub async fn prune(docker: &Docker) -> Result<(usize, i64), String> {
    let response = docker
        .prune_images(Some(PruneImagesOptions::<String> {
            filters: HashMap::new(),
        }))
        .await
        .map_err(|e| format!("Failed to prune images: {e}"))?;

    let removed = response
        .images_deleted
        .map(|items| items.len())
        .unwrap_or(0);
    Ok((removed, response.space_reclaimed.unwrap_or(0)))
}

/// Creates and starts a container from the image with Docker defaults.
pub async fn run(docker: &Docker, image: &str) -> Result<String, String> {
    let config = Config::<String> {
        image: Some(image.to_string()),
        ..Default::default()
    };

    let created = docker
        .create_container(None::<CreateContainerOptions<String>>, config)
        .await
        .map_err(|e| format!("Failed to create container from {image}: {e}"))?;

    if let Err(err) = docker
        .start_container(&created.id, None::<StartContainerOptions<String>>)
        .await
    {
        let _ = docker
            .remove_container(
                &created.id,
                Some(bollard::container::RemoveContainerOptions {
                    force: true,
                    ..Default::default()
                }),
            )
            .await;
        return Err(format!("Container created but failed to start: {err}"));
    }

    Ok(created.id)
}

pub async fn launch_service(docker:&Docker,kind:&str,image:&str,name:&str,host_port:&str,raw_env:&str,raw_volumes:&str,raw_command:&str)->Result<String,String> {
    crate::docker::clone::validate_name(name)?;
    if image.trim().is_empty(){return Err("Image reference is required.".into())}
    let (container_port,protocol,group)=match kind {"postgres"=>(5432,"tcp","database"),"mysql"|"mariadb"=>(3306,"tcp","database"),"redis"=>(6379,"tcp","database"),"mongo"=>(27017,"tcp","database"),"nginx"|"caddy"|"traefik"=>(80,"tcp","web"),"asterisk"=>(5060,"udp","telephony"),_=>return Err("Select a supported service preset.".into())};
    let mut stream=docker.create_image(Some(CreateImageOptions::<String>{from_image:image.to_string(),..Default::default()}),None,None);
    while let Some(item)=stream.next().await {let info=item.map_err(|e|format!("Could not pull {image}: {e}"))?;if let Some(error)=info.error{return Err(error)}}
    let secret=uuid::Uuid::new_v4().simple().to_string();
    let mut env:Vec<String>=raw_env.split([',','\n']).map(str::trim).filter(|v|!v.is_empty()).map(str::to_string).collect();
    let mut generated=false;
    let ensure=|env:&mut Vec<String>,key:&str,value:String| {if !env.iter().any(|v|v.starts_with(&format!("{key}="))){env.push(format!("{key}={value}"));}};
    let ensure_secret=|env:&mut Vec<String>,key:&str,value:&str|->bool { if let Some(entry)=env.iter_mut().find(|v|v.starts_with(&format!("{key}="))) { if entry.ends_with('=') {*entry=format!("{key}={value}");true}else{false} }else{env.push(format!("{key}={value}"));true} };
    match kind {
        "postgres"=>{ensure(&mut env,"POSTGRES_DB","app".into());ensure(&mut env,"POSTGRES_USER","dockforge".into());generated=ensure_secret(&mut env,"POSTGRES_PASSWORD",&secret);},
        "mysql"|"mariadb"=>{ensure(&mut env,"MYSQL_DATABASE","app".into());ensure(&mut env,"MYSQL_USER","dockforge".into());generated=ensure_secret(&mut env,"MYSQL_ROOT_PASSWORD",&secret);generated|=ensure_secret(&mut env,"MYSQL_PASSWORD",&secret);},
        "mongo"=>{ensure(&mut env,"MONGO_INITDB_ROOT_USERNAME","dockforge".into());generated=ensure_secret(&mut env,"MONGO_INITDB_ROOT_PASSWORD",&secret);},
        _=>{}
    }
    let mut exposed=HashMap::new();exposed.insert(format!("{container_port}/{protocol}"),HashMap::new());
    let mut bindings=HashMap::new();
    if let Ok(port)=host_port.trim().parse::<u16>() {bindings.insert(format!("{container_port}/{protocol}"),Some(vec![PortBinding{host_ip:Some("127.0.0.1".into()),host_port:Some(port.to_string())}]));}
    let binds:Vec<String>=raw_volumes.split([',','\n']).map(str::trim).filter(|v|!v.is_empty()).map(str::to_string).collect();
    let labels=HashMap::from([("io.dockforge.group".into(),group.into()),("io.dockforge.template".into(),kind.into())]);
    let command:Vec<String>=raw_command.split(',').map(str::trim).filter(|s|!s.is_empty()).map(str::to_string).collect();
    let config=Config::<String>{image:Some(image.into()),env:Some(env),cmd:if command.is_empty(){None}else{Some(command)},labels:Some(labels),exposed_ports:Some(exposed),host_config:Some(HostConfig{port_bindings:if bindings.is_empty(){None}else{Some(bindings)},binds:if binds.is_empty(){None}else{Some(binds)},..Default::default()}),..Default::default()};
    let created=docker.create_container(Some(CreateContainerOptions{name,platform:None}),config).await.map_err(|e|format!("Could not create {kind}: {e}"))?;
    if let Err(e)=docker.start_container(&created.id,None::<StartContainerOptions<String>>).await {let _=docker.remove_container(&created.id,None).await;return Err(format!("Could not start {kind}: {e}"))}
    let mut notice=format!("{kind} started as {name}; service port {container_port}/{protocol} is bound to loopback when a host port is set.");
    if generated {notice.push_str(&format!(" Generated credential: {secret}"));}
    Ok(notice)
}

/// Pulls an image and emits progress messages from the Docker stream.
pub fn pull(docker: Docker, image: String, credentials: Option<bollard::auth::DockerCredentials>) -> impl Stream<Item = PullEvent> + Send + 'static {
    iced::stream::channel(64, move |mut output: mpsc::Sender<PullEvent>| async move {
        let options = CreateImageOptions::<String> {
            from_image: image.clone(),
            ..Default::default()
        };

        let mut stream = docker.create_image(Some(options), None, credentials);
        let mut last_status = String::new();

        while let Some(item) = stream.next().await {
            match item {
                Ok(info) => {
                    if let Some(error) = info.error {
                        let _ = output.send(PullEvent::Error(error)).await;
                        return;
                    }

                    let status = info.status.unwrap_or_default();
                    let progress = info.progress.unwrap_or_default();
                    if status.is_empty() && progress.is_empty() {
                        continue;
                    }

                    let line = if progress.is_empty() {
                        status.clone()
                    } else {
                        format!("{status} {progress}")
                    };
                    if line == last_status {
                        continue;
                    }
                    last_status = line.clone();

                    if output
                        .send(PullEvent::Progress { status, progress })
                        .await
                        .is_err()
                    {
                        return;
                    }
                }
                Err(err) => {
                    let _ = output
                        .send(PullEvent::Error(format!("Image pull failed: {err}")))
                        .await;
                    return;
                }
            }
        }

        let _ = output.send(PullEvent::Done).await;
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id: &str, tags: &[&str]) -> ImageInfo {
        ImageInfo {
            id: id.to_string(),
            tags: tags.iter().map(|tag| tag.to_string()).collect(),
            size: 0,
            created: 0,
            containers: 0,
        }
    }

    #[test]
    fn short_id_strips_sha256_prefix() {
        let image = sample("sha256:0123456789abcdef0123", &["nginx:latest"]);
        assert_eq!(image.short_id(), "0123456789ab");
    }

    #[test]
    fn reference_prefers_real_tag() {
        let image = sample("sha256:abc", &["<none>:<none>", "alpine:3.20"]);
        assert_eq!(image.reference(), "alpine:3.20");
    }

    #[test]
    fn dangling_image_uses_id_as_reference() {
        let image = sample("sha256:abc", &[]);
        assert!(image.is_dangling());
        assert_eq!(image.reference(), "sha256:abc");
    }

    #[test]
    fn tagged_image_is_not_dangling() {
        let image = sample("sha256:abc", &["postgres:16"]);
        assert!(!image.is_dangling());
    }
}
