use bollard::container::{
    DownloadFromContainerOptions, UploadToContainerOptions,
};
use bollard::image::{
    CommitContainerOptions, ImportImageOptions, RemoveImageOptions,
};
use bollard::models::ContainerInspectResponse;
use bollard::Docker;
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use iced::futures::StreamExt;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;
use tokio_util::io::ReaderStream;

const FORMAT: &str = "dockforge-backup";
const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolumeEntry {
    /// File name inside the `volumes/` folder of the archive.
    pub file: String,
    pub name: String,
    pub destination: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupManifest {
    pub format: String,
    pub version: u32,
    pub created: String,
    pub container_name: String,
    pub container_id: String,
    pub image_tag: String,
    pub was_running: bool,
    pub volumes: Vec<VolumeEntry>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct BackupMetadata {
    manifest: BackupManifest,
    inspect: ContainerInspectResponse,
}

#[derive(Debug, Clone)]
pub struct BackupReport {
    pub path: PathBuf,
    pub bytes: u64,
    pub volumes: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct RestoreReport {
    pub container_id: String,
    pub name: String,
    pub image: String,
    pub volumes_restored: usize,
    pub started: bool,
}

pub fn default_backup_dir() -> PathBuf {
    if let Some(dirs) = directories::UserDirs::new() {
        if let Some(downloads) = dirs.download_dir() {
            return downloads.join("DockForge");
        }
        return dirs.home_dir().join("DockForge");
    }

    std::env::temp_dir().join("dockforge")
}

pub async fn full_backup(
    docker: &Docker,
    container_id: &str,
    include_volumes: bool,
    destination_dir: &Path,
) -> Result<BackupReport, String> {
    std::fs::create_dir_all(destination_dir)
        .map_err(|e| format!("Failed to create backup directory: {e}"))?;

    let inspect = docker
        .inspect_container(
            container_id,
            None::<bollard::container::InspectContainerOptions>,
        )
        .await
        .map_err(|e| format!("Failed to inspect container: {e}"))?;

    let name = inspect
        .name
        .as_deref()
        .unwrap_or("container")
        .trim_start_matches('/')
        .to_string();
    let safe_name = sanitize_file_name(&name);
    let timestamp = chrono::Utc::now().format("%Y%m%d-%H%M%S").to_string();

    let final_path = destination_dir.join(format!("{safe_name}-{timestamp}.dockforge.tar.gz"));
    let work_dir = std::env::temp_dir().join(format!("dockforge-backup-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&work_dir)
        .map_err(|e| format!("Failed to create temporary directory: {e}"))?;

    let result =
        full_backup_inner(docker, container_id, include_volumes, &inspect, &name, &safe_name, &timestamp, &work_dir, &final_path)
            .await;

    let _ = std::fs::remove_dir_all(&work_dir);
    result
}

#[allow(clippy::too_many_arguments)]
async fn full_backup_inner(
    docker: &Docker,
    container_id: &str,
    include_volumes: bool,
    inspect: &ContainerInspectResponse,
    name: &str,
    safe_name: &str,
    timestamp: &str,
    work_dir: &Path,
    final_path: &Path,
) -> Result<BackupReport, String> {
    let repo = format!("dockforge/backup-{safe_name}");
    let tag = timestamp.replace('-', "");
    let image_tag = format!("{repo}:{tag}");

    docker
        .commit_container(
            CommitContainerOptions {
                container: container_id.to_string(),
                repo: repo.clone(),
                tag: tag.clone(),
                comment: "DockForge container backup".to_string(),
                author: "DockForge".to_string(),
                pause: true,
                changes: None,
            },
            bollard::container::Config::<String>::default(),
        )
        .await
        .map_err(|e| format!("Failed to snapshot container image: {e}"))?;

    let image_path = work_dir.join("image.tar");
    let export_result = export_image_to_file(docker, &image_tag, &image_path).await;
    // The temporary tag only exists to produce the archive.
    let _ = docker
        .remove_image(
            &image_tag,
            Some(RemoveImageOptions {
                force: true,
                noprune: true,
            }),
            None,
        )
        .await;
    if let Err(err) = export_result {
        return Err(err);
    }

    let mut manifest = BackupManifest {
        format: FORMAT.to_string(),
        version: FORMAT_VERSION,
        created: chrono::Utc::now().to_rfc3339(),
        container_name: name.to_string(),
        container_id: container_id.to_string(),
        image_tag: image_tag.clone(),
        was_running: inspect
            .state
            .as_ref()
            .and_then(|s| s.running)
            .unwrap_or(false),
        volumes: Vec::new(),
        warnings: Vec::new(),
    };

    if include_volumes {
        let mounts = inspect.mounts.clone().unwrap_or_default();
        for (index, mount) in mounts.into_iter().enumerate() {
            let is_volume = mount
                .typ
                .map(|t| t.to_string() == "volume")
                .unwrap_or(false);
            let Some(volume_name) = mount.name.clone() else {
                continue;
            };
            let Some(destination) = mount.destination.clone() else {
                continue;
            };
            if !is_volume || destination.is_empty() {
                continue;
            }

            let file_name = format!("vol-{index}-{}.tar", sanitize_file_name(&volume_name));
            let temp_path = work_dir.join(&file_name);

            match download_path_to_file(docker, container_id, &destination, &temp_path).await {
                Ok(bytes) => manifest.volumes.push(VolumeEntry {
                    file: file_name,
                    name: volume_name,
                    destination,
                    bytes,
                }),
                Err(err) => manifest.warnings.push(format!(
                    "Volume '{volume_name}' skipped: {err}"
                )),
            }
        }
    }

    let metadata = BackupMetadata {
        manifest: manifest.clone(),
        inspect: inspect.clone(),
    };
    let metadata_bytes = serde_json::to_vec_pretty(&metadata)
        .map_err(|e| format!("Failed to serialize backup metadata: {e}"))?;

    let image_path = image_path.clone();
    let volume_files: Vec<(PathBuf, String)> = manifest
        .volumes
        .iter()
        .map(|entry| (work_dir.join(&entry.file), format!("volumes/{}", entry.file)))
        .collect();
    let output_path = final_path.to_path_buf();

    let written = tokio::task::spawn_blocking(move || {
        write_archive(&output_path, &metadata_bytes, &image_path, &volume_files)
    })
    .await
    .map_err(|e| format!("Backup task failed: {e}"))?
    ?;

    Ok(BackupReport {
        path: final_path.to_path_buf(),
        bytes: written,
        volumes: manifest.volumes.len(),
        warnings: manifest.warnings,
    })
}

async fn export_image_to_file(
    docker: &Docker,
    image_tag: &str,
    path: &Path,
) -> Result<(), String> {
    let mut file = tokio::fs::File::create(path)
        .await
        .map_err(|e| format!("Failed to create image archive: {e}"))?;

    let mut stream = docker.export_images(&[image_tag]);

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("Failed to export image: {e}"))?;
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Failed to write image archive: {e}"))?;
    }

    file.flush()
        .await
        .map_err(|e| format!("Failed to flush image archive: {e}"))?;
    Ok(())
}

async fn download_path_to_file(
    docker: &Docker,
    container_id: &str,
    path: &str,
    destination: &Path,
) -> Result<u64, String> {
    let mut file = tokio::fs::File::create(destination)
        .await
        .map_err(|e| format!("Failed to create volume archive: {e}"))?;

    let mut stream = docker.download_from_container(
        container_id,
        Some(DownloadFromContainerOptions { path }),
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
        return Err("archive is empty".to_string());
    }

    Ok(bytes)
}

fn write_archive(
    output_path: &Path,
    metadata: &[u8],
    image_path: &Path,
    volume_files: &[(PathBuf, String)],
) -> Result<u64, String> {
    let file = File::create(output_path)
        .map_err(|e| format!("Failed to create backup archive: {e}"))?;
    let encoder = GzEncoder::new(file, Compression::default());
    let mut builder = tar::Builder::new(encoder);

    append_bytes(&mut builder, "metadata.json", metadata)?;
    builder
        .append_path_with_name(image_path, "image.tar")
        .map_err(|e| format!("Failed to add image to archive: {e}"))?;

    for (path, name) in volume_files {
        builder
            .append_path_with_name(path, name)
            .map_err(|e| format!("Failed to add volume to archive: {e}"))?;
    }

    let encoder = builder
        .into_inner()
        .map_err(|e| format!("Failed to finalize archive: {e}"))?;
    let file = encoder
        .finish()
        .map_err(|e| format!("Failed to compress archive: {e}"))?;
    let bytes = file
        .metadata()
        .map(|m| m.len())
        .map_err(|e| format!("Failed to read archive size: {e}"))?;

    Ok(bytes)
}

fn append_bytes(
    builder: &mut tar::Builder<GzEncoder<File>>,
    name: &str,
    data: &[u8],
) -> Result<(), String> {
    let mut header = tar::Header::new_gnu();
    header.set_size(data.len() as u64);
    header.set_mode(0o644);
    header.set_mtime(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    );
    header.set_cksum();

    builder
        .append_data(&mut header, name, data)
        .map_err(|e| format!("Failed to add metadata to archive: {e}"))
}

pub async fn quick_export(
    docker: &Docker,
    container_id: &str,
    destination_dir: &Path,
) -> Result<BackupReport, String> {
    std::fs::create_dir_all(destination_dir)
        .map_err(|e| format!("Failed to create export directory: {e}"))?;

    let inspect = docker
        .inspect_container(
            container_id,
            None::<bollard::container::InspectContainerOptions>,
        )
        .await
        .map_err(|e| format!("Failed to inspect container: {e}"))?;

    let name = inspect
        .name
        .as_deref()
        .unwrap_or("container")
        .trim_start_matches('/')
        .to_string();
    let timestamp = chrono::Utc::now().format("%Y%m%d-%H%M%S").to_string();
    let path = destination_dir.join(format!(
        "{}-{timestamp}.tar",
        sanitize_file_name(&name)
    ));

    let mut file = tokio::fs::File::create(&path)
        .await
        .map_err(|e| format!("Failed to create export file: {e}"))?;
    let mut stream = docker.export_container(container_id);
    let mut bytes = 0u64;

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("Failed to export container filesystem: {e}"))?;
        bytes += chunk.len() as u64;
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Failed to write export file: {e}"))?;
    }

    file.flush()
        .await
        .map_err(|e| format!("Failed to flush export file: {e}"))?;

    Ok(BackupReport {
        path,
        bytes,
        volumes: 0,
        warnings: Vec::new(),
    })
}

pub async fn restore(docker: &Docker, archive_path: &Path) -> Result<RestoreReport, String> {
    if !archive_path.exists() {
        return Err(format!("Archive not found: {}", archive_path.display()));
    }

    let work_dir = std::env::temp_dir().join(format!("dockforge-restore-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&work_dir)
        .map_err(|e| format!("Failed to create temporary directory: {e}"))?;

    let result = restore_inner(docker, archive_path, &work_dir).await;
    let _ = std::fs::remove_dir_all(&work_dir);
    result
}

async fn restore_inner(
    docker: &Docker,
    archive_path: &Path,
    work_dir: &Path,
) -> Result<RestoreReport, String> {
    let archive = archive_path.to_path_buf();
    let work = work_dir.to_path_buf();
    tokio::task::spawn_blocking(move || extract_archive(&archive, &work))
        .await
        .map_err(|e| format!("Restore task failed: {e}"))?
        ?;

    let metadata_path = work_dir.join("metadata.json");
    let metadata_bytes = std::fs::read(&metadata_path)
        .map_err(|e| format!("Archive is missing metadata.json: {e}"))?;
    let metadata: BackupMetadata = serde_json::from_slice(&metadata_bytes)
        .map_err(|e| format!("Invalid backup metadata: {e}"))?;

    if metadata.manifest.format != FORMAT || metadata.manifest.version > FORMAT_VERSION {
        return Err(format!(
            "Unsupported backup format '{}' version {}",
            metadata.manifest.format, metadata.manifest.version
        ));
    }

    let image_path = work_dir.join("image.tar");
    if !image_path.exists() {
        return Err("Archive is missing image.tar".to_string());
    }

    import_image(docker, &image_path).await?;

    let name = format!(
        "{}-restored-{}",
        sanitize_file_name(&metadata.manifest.container_name),
        chrono::Utc::now().format("%H%M%S")
    );

    let mut config = bollard::container::Config::<String>::from(
        metadata
            .inspect
            .config
            .clone()
            .ok_or_else(|| "Backup metadata has no container configuration".to_string())?,
    );
    config.image = Some(metadata.manifest.image_tag.clone());
    config.host_config = metadata.inspect.host_config.clone();
    config.networking_config = None;

    let created = docker
        .create_container(
            Some(bollard::container::CreateContainerOptions {
                name: name.clone(),
                platform: None,
            }),
            config,
        )
        .await
        .map_err(|e| format!("Failed to create restored container: {e}"))?;

    let mut volumes_restored = 0usize;
    for entry in &metadata.manifest.volumes {
        let path = work_dir.join("volumes").join(&entry.file);
        if !path.exists() {
            continue;
        }

        let file = tokio::fs::File::open(&path)
            .await
            .map_err(|e| format!("Failed to open volume archive: {e}"))?;
        let stream = ReaderStream::new(file).filter_map(|chunk| async move { chunk.ok() });

        docker
            .upload_to_container_streaming(
                &created.id,
                Some(UploadToContainerOptions {
                    path: entry.destination.clone(),
                    no_overwrite_dir_non_dir: "false".to_string(),
                }),
                stream,
            )
            .await
            .map_err(|e| format!("Failed to restore volume '{}': {e}", entry.name))?;
        volumes_restored += 1;
    }

    let started = metadata.manifest.was_running;
    if started {
        docker
            .start_container(&created.id, None::<bollard::container::StartContainerOptions<String>>)
            .await
            .map_err(|e| format!("Container restored but failed to start: {e}"))?;
    }

    Ok(RestoreReport {
        container_id: created.id,
        name,
        image: metadata.manifest.image_tag,
        volumes_restored,
        started,
    })
}

async fn import_image(docker: &Docker, path: &Path) -> Result<(), String> {
    let file = tokio::fs::File::open(path)
        .await
        .map_err(|e| format!("Failed to open image archive: {e}"))?;
    let stream = ReaderStream::new(file).filter_map(|chunk| async move { chunk.ok() });

    let mut import = docker.import_image_stream(ImportImageOptions { quiet: true }, stream, None);

    while let Some(result) = import.next().await {
        result.map_err(|e| format!("Failed to import image: {e}"))?;
    }

    Ok(())
}

fn extract_archive(archive_path: &Path, work_dir: &Path) -> Result<(), String> {
    let file = File::open(archive_path)
        .map_err(|e| format!("Failed to open backup archive: {e}"))?;
    let decoder = GzDecoder::new(file);
    let mut archive = tar::Archive::new(decoder);

    archive
        .unpack(work_dir)
        .map_err(|e| format!("Failed to extract backup archive: {e}"))?;

    // Basic sanity check against archives that are valid tarballs but not
    // DockForge backups.
    let metadata = work_dir.join("metadata.json");
    if !metadata.exists() {
        return Err("Not a DockForge backup: metadata.json is missing".to_string());
    }

    Ok(())
}

/// Reads only the manifest of a backup archive without extracting the image.
pub fn read_manifest(archive_path: &Path) -> Result<BackupManifest, String> {
    let file = File::open(archive_path)
        .map_err(|e| format!("Failed to open backup archive: {e}"))?;
    let decoder = GzDecoder::new(file);
    let mut archive = tar::Archive::new(decoder);

    for entry in archive
        .entries()
        .map_err(|e| format!("Failed to read backup archive: {e}"))?
    {
        let mut entry = entry.map_err(|e| format!("Failed to read backup entry: {e}"))?;
        let path = entry
            .path()
            .map_err(|e| format!("Invalid archive entry: {e}"))?
            .to_path_buf();
        if path == Path::new("metadata.json") {
            let mut bytes = Vec::new();
            entry
                .read_to_end(&mut bytes)
                .map_err(|e| format!("Failed to read metadata: {e}"))?;
            let metadata: BackupMetadata = serde_json::from_slice(&bytes)
                .map_err(|e| format!("Invalid backup metadata: {e}"))?;
            return Ok(metadata.manifest);
        }
    }

    Err("Not a DockForge backup: metadata.json is missing".to_string())
}

fn sanitize_file_name(value: &str) -> String {
    let out: String = value
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = out.trim_matches(|c| matches!(c, '-' | '_' | '.'));
    if trimmed.is_empty() {
        "container".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_file_names() {
        assert_eq!(sanitize_file_name("web_app/1"), "web_app-1");
        assert_eq!(sanitize_file_name("../.."), "container");
        assert_eq!(sanitize_file_name("My Container"), "My-Container");
    }

    #[test]
    fn archive_round_trip_with_manifest() {
        let dir = std::env::temp_dir().join(format!("dockforge-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let archive_path = dir.join("test.dockforge.tar.gz");
        let image_path = dir.join("image.tar");
        std::fs::write(&image_path, b"fake image layer").unwrap();

        let manifest = BackupManifest {
            format: FORMAT.to_string(),
            version: FORMAT_VERSION,
            created: "2026-01-01T00:00:00Z".to_string(),
            container_name: "demo".to_string(),
            container_id: "abc".to_string(),
            image_tag: "dockforge/backup-demo:1".to_string(),
            was_running: true,
            volumes: Vec::new(),
            warnings: Vec::new(),
        };
        let metadata = BackupMetadata {
            manifest,
            inspect: ContainerInspectResponse::default(),
        };
        let bytes = serde_json::to_vec(&metadata).unwrap();

        let written = write_archive(&archive_path, &bytes, &image_path, &[]).unwrap();
        assert!(written > 0);

        let read_back = read_manifest(&archive_path).unwrap();
        assert_eq!(read_back.container_name, "demo");
        assert_eq!(read_back.image_tag, "dockforge/backup-demo:1");
        assert!(read_back.was_running);

        let extract_dir = dir.join("extract");
        extract_archive(&archive_path, &extract_dir).unwrap();
        assert!(extract_dir.join("image.tar").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_missing_metadata() {
        let dir = std::env::temp_dir().join(format!("dockforge-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let archive_path = dir.join("image-only.tar.gz");

        let file = File::create(&archive_path).unwrap();
        let encoder = GzEncoder::new(file, Compression::default());
        let mut builder = tar::Builder::new(encoder);
        append_bytes(&mut builder, "image.tar", b"nope").unwrap();
        let encoder = builder.into_inner().unwrap();
        encoder.finish().unwrap();

        assert!(read_manifest(&archive_path).is_err());
        assert!(extract_archive(&archive_path, &dir.join("out")).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
