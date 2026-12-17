use crate::config::{DockerEndpoint, HostProfile};
use crate::docker::ssh_tunnel::{SshTunnel, SshTunnelTarget};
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

/// Normalizes a configured local endpoint to the `//./pipe/name` form that
/// bollard's named-pipe connector expects.
#[cfg(windows)]
fn named_pipe_path(path: &str) -> String {
    let trimmed = path.trim();
    let without_scheme = trimmed.strip_prefix("npipe://").unwrap_or(trimmed);
    without_scheme.replace('\\', "/")
}

impl DockerConnection {
    pub async fn connect(profile: &HostProfile) -> Result<Self, String> {
        match &profile.endpoint {
            DockerEndpoint::LocalSocket { path } => {
                let path_str = path.to_string_lossy().to_string();
                #[cfg(windows)]
                let docker = {
                    let pipe = named_pipe_path(&path_str);
                    Docker::connect_with_named_pipe(&pipe, 120, API_DEFAULT_VERSION)
                        .map_err(|e| format!("Named pipe error: {e}"))?
                };
                #[cfg(not(windows))]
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
                let docker = match tunnel.target() {
                    SshTunnelTarget::UnixSocket(path) => {
                        #[cfg(not(windows))]
                        {
                            Docker::connect_with_unix(
                                &path.to_string_lossy(),
                                120,
                                API_DEFAULT_VERSION,
                            )
                            .map_err(|e| format!("SSH tunnel socket error: {e}"))?
                        }
                        #[cfg(windows)]
                        {
                            return Err(format!(
                                "Unix socket SSH tunnels are not available on Windows: {}",
                                path.display()
                            ));
                        }
                    }
                    SshTunnelTarget::Tcp(local_port) => Docker::connect_with_http(
                        &format!("http://127.0.0.1:{local_port}"),
                        120,
                        API_DEFAULT_VERSION,
                    )
                    .map_err(|e| format!("SSH tunnel TCP error: {e}"))?,
                };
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
