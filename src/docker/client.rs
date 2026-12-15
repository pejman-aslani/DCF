use crate::config::{DockerEndpoint, HostProfile};
use crate::docker::ssh_tunnel::SshTunnel;
use bollard::{API_DEFAULT_VERSION, Docker};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct EngineSummary {
    pub name: String,
    pub server_version: String,
    pub os: String,
    pub architecture: String,
    pub cpus: i64,
    pub mem_total_bytes: i64,
    pub containers_total: i64,
    pub containers_running: i64,
    pub containers_paused: i64,
    pub containers_stopped: i64,
    pub images_count: i64,
}

#[derive(Clone)]
pub struct DockerConnection {
    pub docker: Docker,
    _tunnel: Option<Arc<SshTunnel>>,
}

impl std::fmt::Debug for DockerConnection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DockerConnection").finish()
    }
}

impl DockerConnection {
    pub async fn connect(profile: &HostProfile) -> Result<Self, String> {
        match &profile.endpoint {
            DockerEndpoint::LocalSocket { path } => {
                let path_str = path.to_string_lossy().to_string();
                let docker = Docker::connect_with_unix(&path_str, 120, API_DEFAULT_VERSION)
                    .map_err(|e| format!("Unix socket error: {e}"))?;
                docker
                    .ping()
                    .await
                    .map_err(|e| format!("Docker ping failed: {e}"))?;
                Ok(Self {
                    docker,
                    _tunnel: None,
                })
            }
            DockerEndpoint::Tcp { url } => {
                let docker = Docker::connect_with_http(url, 120, API_DEFAULT_VERSION)
                    .map_err(|e| format!("TCP connection error: {e}"))?;
                docker
                    .ping()
                    .await
                    .map_err(|e| format!("Docker ping failed: {e}"))?;
                Ok(Self {
                    docker,
                    _tunnel: None,
                })
            }
            DockerEndpoint::Tls {
                url,
                ca_path,
                cert_path,
                key_path,
            } => {
                let docker = Docker::connect_with_ssl(
                    url,
                    key_path,
                    cert_path,
                    ca_path,
                    120,
                    API_DEFAULT_VERSION,
                )
                .map_err(|e| format!("TLS connection error: {e}"))?;
                docker
                    .ping()
                    .await
                    .map_err(|e| format!("Docker ping failed: {e}"))?;
                Ok(Self {
                    docker,
                    _tunnel: None,
                })
            }
            DockerEndpoint::Ssh {
                user,
                host,
                port,
                identity_file,
                remote_socket,
            } => {
                let tunnel = SshTunnel::start(
                    &profile.id,
                    user,
                    host,
                    *port,
                    identity_file.as_deref(),
                    remote_socket,
                )
                .await?;
                let sock_str = tunnel.local_socket().to_string_lossy().to_string();
                let docker = Docker::connect_with_unix(&sock_str, 120, API_DEFAULT_VERSION)
                    .map_err(|e| format!("SSH tunnel socket error: {e}"))?;
                docker
                    .ping()
                    .await
                    .map_err(|e| format!("Docker ping via SSH failed: {e}"))?;
                Ok(Self {
                    docker,
                    _tunnel: Some(Arc::new(tunnel)),
                })
            }
        }
    }

    pub async fn fetch_summary(&self) -> Result<EngineSummary, String> {
        Self::summary(&self.docker).await
    }

    /// Fetches engine information without requiring an owned connection handle.
    pub async fn summary(docker: &Docker) -> Result<EngineSummary, String> {
        let info = docker
            .info()
            .await
            .map_err(|e| format!("Failed to fetch Docker info: {e}"))?;
        let version = docker
            .version()
            .await
            .map_err(|e| format!("Failed to fetch Docker version: {e}"))?;

        Ok(EngineSummary {
            name: info.name.unwrap_or_else(|| "docker-host".to_string()),
            server_version: version.version.unwrap_or_else(|| "unknown".to_string()),
            os: info.operating_system.unwrap_or_else(|| "Linux".to_string()),
            architecture: info.architecture.unwrap_or_else(|| "x86_64".to_string()),
            cpus: info.ncpu.unwrap_or(0),
            mem_total_bytes: info.mem_total.unwrap_or(0),
            containers_total: info.containers.unwrap_or(0),
            containers_running: info.containers_running.unwrap_or(0),
            containers_paused: info.containers_paused.unwrap_or(0),
            containers_stopped: info.containers_stopped.unwrap_or(0),
            images_count: info.images.unwrap_or(0),
        })
    }
}
