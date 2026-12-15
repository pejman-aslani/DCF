use bollard::Docker;
use bollard::container::{
    Config, CreateContainerOptions, DownloadFromContainerOptions, RemoveContainerOptions,
};
use bollard::models::HostConfig;
use bollard::volume::{
    CreateVolumeOptions, ListVolumesOptions, PruneVolumesOptions, RemoveVolumeOptions,
};
use iced::futures::StreamExt;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

#[derive(Debug, Clone)]
pub struct VolumeInfo {
    pub name: String,
    pub driver: String,
    pub mountpoint: String,
    pub scope: String,
    pub created_at: Option<String>,
    pub size_bytes: Option<i64>,
    pub ref_count: Option<i64>,
    pub labels: Vec<(String,String)>,
}

impl VolumeInfo {
    pub fn in_use(&self) -> bool {
        self.ref_count.unwrap_or(0) > 0
    }
}

pub async fn list(docker: &Docker) -> Result<Vec<VolumeInfo>, String> {
    let response = docker
        .list_volumes(Some(ListVolumesOptions::<String> {
            filters: HashMap::new(),
        }))
        .await
        .map_err(|e| format!("Failed to list volumes: {e}"))?;

    let mut volumes: Vec<VolumeInfo> = response
        .volumes
        .unwrap_or_default()
        .into_iter()
        .map(|volume| {
            let mut labels:Vec<(String,String)>=volume.labels.into_iter().collect();
            labels.sort();
            let (size_bytes, ref_count) = match volume.usage_data {
                Some(usage) => (Some(usage.size), Some(usage.ref_count)),
                None => (None, None),
            };
            VolumeInfo {
                labels,
                name: volume.name,
                driver: volume.driver,
                mountpoint: volume.mountpoint,
                scope: volume.scope.map(|s| s.to_string()).unwrap_or_default(),
                created_at: volume.created_at.map(|d| d.to_string()),
                size_bytes,
                ref_count,
            }
        })
        .collect();

    volumes.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(volumes)
}

pub async fn create(docker: &Docker, name: &str, driver: &str) -> Result<(), String> {
    let driver = if driver.trim().is_empty() {
        "local"
    } else {
        driver.trim()
    };

    docker
        .create_volume(CreateVolumeOptions::<String> {
            name: name.to_string(),
            driver: driver.to_string(),
            driver_opts: HashMap::new(),
            labels: HashMap::new(),
        })
        .await
        .map(|_| ())
        .map_err(|e| format!("Failed to create volume: {e}"))
}

pub async fn remove(docker: &Docker, name: &str, force: bool) -> Result<(), String> {
    docker
        .remove_volume(name, Some(RemoveVolumeOptions { force }))
        .await
        .map_err(|e| format!("Failed to remove volume: {e}"))
}

pub async fn prune(docker: &Docker) -> Result<(usize, i64), String> {
    let response = docker
        .prune_volumes(Some(PruneVolumesOptions::<String> {
            filters: HashMap::new(),
        }))
        .await
        .map_err(|e| format!("Failed to prune volumes: {e}"))?;

    let removed = response
        .volumes_deleted
        .map(|items| items.len())
        .unwrap_or(0);
    Ok((removed, response.space_reclaimed.unwrap_or(0)))
}

/// Archives the contents of a volume to `<destination>/volumes/<name>-<timestamp>.tar`.
///
/// Docker has no direct volume export endpoint, so this creates a stopped
/// helper container with the volume mounted at `/data` and downloads that path.
pub async fn backup(
    docker: &Docker,
    volume_name: &str,
    destination_dir: &Path,
) -> Result<PathBuf, String> {
    let images = docker
        .list_images(Some(bollard::image::ListImagesOptions::<String> {
            all: false,
            filters: HashMap::new(),
            digests: false,
        }))
        .await
        .map_err(|e| format!("Failed to list images for archive helper: {e}"))?;

    let helper_image = images
        .iter()
        .find(|image| {
            image
                .repo_tags
                .iter()
                .any(|tag| tag.starts_with("busybox") || tag.starts_with("alpine"))
        })
        .or_else(|| images.first())
        .map(|image| image.id.clone())
        .ok_or_else(|| {
            "No local image is available to create an archive helper container. Pull busybox or alpine first."
                .to_string()
        })?;

    let out_dir = destination_dir.join("volumes");
    std::fs::create_dir_all(&out_dir)
        .map_err(|e| format!("Failed to create volume backup directory: {e}"))?;
    let timestamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let safe_name = sanitize_file_name(volume_name);
    let path = out_dir.join(format!("{safe_name}-{timestamp}.tar"));

    let config = Config::<String> {
        image: Some(helper_image),
        host_config: Some(HostConfig {
            binds: Some(vec![format!("{volume_name}:/data")]),
            ..Default::default()
        }),
        ..Default::default()
    };

    let helper = docker
        .create_container(None::<CreateContainerOptions<String>>, config)
        .await
        .map_err(|e| format!("Failed to create archive helper container: {e}"))?;

    let result = download_volume(docker, &helper.id, &path).await;
    let _ = docker
        .remove_container(
            &helper.id,
            Some(RemoveContainerOptions {
                force: true,
                ..Default::default()
            }),
        )
        .await;

    result.map(|_| path)
}

async fn download_volume(docker: &Docker, container_id: &str, path: &Path) -> Result<(), String> {
    let mut file = tokio::fs::File::create(path)
        .await
        .map_err(|e| format!("Failed to create volume archive: {e}"))?;

    let mut stream = docker.download_from_container(
        container_id,
        Some(DownloadFromContainerOptions { path: "/data" }),
    );

    let mut bytes = 0u64;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("Failed to download volume contents: {e}"))?;
        bytes += chunk.len() as u64;
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Failed to write volume archive: {e}"))?;
    }

    file.flush()
        .await
        .map_err(|e| format!("Failed to flush volume archive: {e}"))?;

    if bytes == 0 {
        return Err("Volume archive is empty".to_string());
    }
    Ok(())
}

fn sanitize_file_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_volume_file_name() {
        assert_eq!(sanitize_file_name("my_volume-1.2"), "my_volume-1.2");
        assert_eq!(sanitize_file_name("a/b c"), "a_b_c");
        assert_eq!(sanitize_file_name("db:prod"), "db_prod");
    }

    #[test]
    fn in_use_requires_positive_ref_count() {
        let mut volume = VolumeInfo {
            name: "v".to_string(),
            driver: "local".to_string(),
            mountpoint: "/var/lib/docker/volumes/v/_data".to_string(),
            scope: "local".to_string(),
            created_at: None,
            size_bytes: Some(10),
            ref_count: Some(0),
            labels: vec![],
        };
        assert!(!volume.in_use());
        volume.ref_count = Some(2);
        assert!(volume.in_use());
        volume.ref_count = None;
        assert!(!volume.in_use());
    }
}
