use bollard::Docker;
use bollard::container::LogOutput;
use bollard::exec::{CreateExecOptions, StartExecOptions, StartExecResults};
use iced::futures::SinkExt;
use iced::futures::StreamExt;
use iced::futures::channel::mpsc;
use iced::futures::stream::Stream;

#[derive(Debug, Clone)]
pub enum ExecEvent {
    Output(String),
    Finished { exit_code: Option<i64> },
    Error(String),
}

/// Runs one command inside a container and streams stdout/stderr back.
///
/// Uses `/bin/bash -c` first and falls back to `/bin/sh -c` when the image
/// does not include bash.
pub fn run(
    docker: Docker,
    container_id: String,
    command: String,
) -> impl Stream<Item = ExecEvent> + Send + 'static {
    iced::stream::channel(128, move |mut output: mpsc::Sender<ExecEvent>| async move {
        match run_shell(&docker, &container_id, "/bin/bash", &command, &mut output, true).await {
            Ok(true) => {
                // bash is missing in this image; retry with sh (its error output was suppressed).
                let _ = run_shell(&docker, &container_id, "/bin/sh", &command, &mut output, false)
                    .await;
            }
            Ok(false) => {}
            Err(err) => {
                let _ = output.send(ExecEvent::Error(err)).await;
            }
        }
    })
}

/// Returns Ok(true) when bash itself is missing and a retry with sh is needed.
async fn run_shell(
    docker: &Docker,
    container_id: &str,
    shell: &str,
    command: &str,
    output: &mut mpsc::Sender<ExecEvent>,
    allow_fallback: bool,
) -> Result<bool, String> {
    let created = docker
        .create_exec(
            container_id,
            CreateExecOptions::<String> {
                attach_stdin: Some(false),
                attach_stdout: Some(true),
                attach_stderr: Some(true),
                tty: Some(false),
                cmd: Some(vec![
                    shell.to_string(),
                    "-c".to_string(),
                    command.to_string(),
                ]),
                ..Default::default()
            },
        )
        .await
        .map_err(|e| format!("Failed to create exec session: {e}"))?;

    let started = docker
        .start_exec(
            &created.id,
            Some(StartExecOptions {
                detach: false,
                tty: false,
                output_capacity: Some(8192),
            }),
        )
        .await
        .map_err(|e| format!("Failed to start exec session: {e}"))?;

    let StartExecResults::Attached { output: mut stream, .. } = started else {
        return Err("Exec session did not attach.".to_string());
    };

    let mut first_chunk = true;
    let mut bash_missing = false;

    while let Some(item) = stream.next().await {
        match item {
            Ok(LogOutput::StdOut { message })
            | Ok(LogOutput::StdErr { message })
            | Ok(LogOutput::Console { message }) => {
                let chunk = String::from_utf8_lossy(&message).to_string();
                if first_chunk && allow_fallback && looks_like_missing_shell(&chunk, shell) {
                    bash_missing = true;
                    break;
                }
                first_chunk = false;
                if output.send(ExecEvent::Output(chunk)).await.is_err() {
                    return Ok(false);
                }
            }
            Ok(LogOutput::StdIn { .. }) => {}
            Err(err) => {
                let _ = output
                    .send(ExecEvent::Error(format!("Exec stream error: {err}")))
                    .await;
                return Ok(false);
            }
        }
    }

    if bash_missing {
        return Ok(true);
    }

    let exit_code = docker
        .inspect_exec(&created.id)
        .await
        .ok()
        .and_then(|info| info.exit_code);

    let _ = output.send(ExecEvent::Finished { exit_code }).await;
    Ok(false)
}

fn looks_like_missing_shell(chunk: &str, shell: &str) -> bool {
    let lower = chunk.to_ascii_lowercase();
    let mentions_shell = lower.contains(shell.to_ascii_lowercase().as_str());
    let missing = lower.contains("not found")
        || lower.contains("no such file")
        || lower.contains("cannot execute")
        || lower.contains("stat ");
    mentions_shell && missing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_missing_bash() {
        assert!(looks_like_missing_shell(
            "OCI runtime exec failed: exec: \"/bin/bash\": stat /bin/bash: no such file or directory",
            "/bin/bash"
        ));
        assert!(looks_like_missing_shell("/bin/bash: not found\n", "/bin/bash"));
    }

    #[test]
    fn normal_command_output_is_not_missing_shell() {
        assert!(!looks_like_missing_shell("ls: cannot access 'x'\n", "/bin/bash"));
        assert!(!looks_like_missing_shell("hello\n", "/bin/bash"));
    }
}
