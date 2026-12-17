use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::{Child, Command};

#[derive(Debug, Clone)]
pub enum SshTunnelTarget {
    /// Local Unix socket forwarded to the remote Docker socket (Unix hosts).
    #[cfg_attr(windows, allow(dead_code))]
    UnixSocket(PathBuf),
    /// Local loopback TCP port forwarded to the remote Docker socket (Windows).
    #[cfg_attr(not(windows), allow(dead_code))]
    Tcp(u16),
}

#[derive(Debug)]
pub struct SshTunnel {
    child: Child,
    target: SshTunnelTarget,
}

fn ssh_command(
    user: &str,
    host: &str,
    port: u16,
    identity_file: Option<&Path>,
    forward_spec: &str,
) -> Command {
    let mut cmd = Command::new("ssh");
    cmd.arg("-N")
        .arg("-T")
        .arg("-o")
        .arg("ExitOnForwardFailure=yes")
        .arg("-o")
        .arg("BatchMode=yes")
        .arg("-o")
        .arg("ConnectTimeout=8")
        .arg("-p")
        .arg(port.to_string())
        .arg("-L")
        .arg(forward_spec);

    if let Some(key) = identity_file {
        cmd.arg("-i").arg(key);
    }

    cmd.arg(format!("{user}@{host}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    cmd
}

impl SshTunnel {
    pub async fn start(
        id: &str,
        user: &str,
        host: &str,
        port: u16,
        identity_file: Option<&Path>,
        remote_socket: &str,
    ) -> Result<Self, String> {
        #[cfg(not(windows))]
        {
            let local_socket = std::env::temp_dir().join(format!("dockforge-ssh-{id}.sock"));
            if local_socket.exists() {
                let _ = std::fs::remove_file(&local_socket);
            }

            let forward_spec = format!("{}:{remote_socket}", local_socket.display());
            let mut child = ssh_command(user, host, port, identity_file, &forward_spec)
                .spawn()
                .map_err(|e| format!("Failed to spawn ssh process: {e}"))?;

            for _ in 0..30 {
                if local_socket.exists() {
                    return Ok(Self {
                        child,
                        target: SshTunnelTarget::UnixSocket(local_socket),
                    });
                }
                if let Ok(Some(status)) = child.try_wait() {
                    return Err(format!("SSH tunnel exited early with status: {status}"));
                }
                tokio::time::sleep(Duration::from_millis(150)).await;
            }

            let _ = child.kill().await;
            Err("Timed out waiting for SSH Docker socket tunnel".to_string())
        }

        #[cfg(windows)]
        {
            let _ = id;
            // Windows OpenSSH cannot create a local Unix socket for `-L`, so
            // reserve a free loopback port and forward it to the remote socket.
            let listener = std::net::TcpListener::bind(("127.0.0.1", 0))
                .map_err(|e| format!("Could not reserve a local tunnel port: {e}"))?;
            let local_port = listener
                .local_addr()
                .map_err(|e| format!("Could not read local tunnel port: {e}"))?
                .port();
            drop(listener);

            let forward_spec = format!("127.0.0.1:{local_port}:{remote_socket}");
            let mut child = ssh_command(user, host, port, identity_file, &forward_spec)
                .spawn()
                .map_err(|e| format!("Failed to spawn ssh process: {e}"))?;

            for _ in 0..30 {
                if std::net::TcpStream::connect(("127.0.0.1", local_port)).is_ok() {
                    return Ok(Self {
                        child,
                        target: SshTunnelTarget::Tcp(local_port),
                    });
                }
                if let Ok(Some(status)) = child.try_wait() {
                    return Err(format!("SSH tunnel exited early with status: {status}"));
                }
                tokio::time::sleep(Duration::from_millis(150)).await;
            }

            let _ = child.kill().await;
            Err("Timed out waiting for SSH Docker socket tunnel".to_string())
        }
    }

    pub fn target(&self) -> &SshTunnelTarget {
        &self.target
    }
}

impl Drop for SshTunnel {
    fn drop(&mut self) {
        let _ = self.child.start_kill();
        #[cfg(not(windows))]
        if let SshTunnelTarget::UnixSocket(path) = &self.target
            && path.exists()
        {
            let _ = std::fs::remove_file(path);
        }
    }
}
