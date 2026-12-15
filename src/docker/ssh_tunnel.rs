use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::{Child, Command};

#[derive(Debug)]
pub struct SshTunnel {
    child: Child,
    local_socket: PathBuf,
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
        let local_socket = std::env::temp_dir().join(format!("dockforge-ssh-{id}.sock"));
        if local_socket.exists() {
            let _ = std::fs::remove_file(&local_socket);
        }

        let forward_spec = format!("{}:{remote_socket}", local_socket.display());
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
            .arg(&forward_spec);

        if let Some(key) = identity_file {
            cmd.arg("-i").arg(key);
        }

        cmd.arg(format!("{user}@{host}"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to spawn ssh process: {e}"))?;

        for _ in 0..30 {
            if local_socket.exists() {
                return Ok(Self {
                    child,
                    local_socket,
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

    pub fn local_socket(&self) -> &Path {
        &self.local_socket
    }
}

impl Drop for SshTunnel {
    fn drop(&mut self) {
        let _ = self.child.start_kill();
        if self.local_socket.exists() {
            let _ = std::fs::remove_file(&self.local_socket);
        }
    }
}
