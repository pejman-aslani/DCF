use bollard::Docker;
use bollard::system::EventsOptions;
use iced::futures::StreamExt;
use iced::futures::SinkExt;
use iced::futures::channel::mpsc;
use iced::futures::stream::Stream;
use std::collections::HashMap;
use std::time::Duration;

/// Lifecycle actions that should trigger a container list refresh.
const LIFECYCLE_ACTIONS: &[&str] = &[
    "create",
    "start",
    "restart",
    "stop",
    "die",
    "kill",
    "pause",
    "unpause",
    "destroy",
    "rename",
    "update",
    "health_status",
];

#[derive(Debug, Clone)]
pub struct ContainerEvent {
    pub action: String,
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventStreamState {
    Connected,
    Reconnecting { attempt: u32, delay_secs: u64 },
    Failed(String),
}

#[derive(Debug, Clone)]
pub enum EngineEvent {
    Container(ContainerEvent),
    Status(EventStreamState),
}

/// Long-lived Docker `/events` subscription that reconnects with exponential
/// backoff (2s, 4s, 8s, 16s, capped at 30s) whenever the stream breaks.
/// When `auto_reconnect` is false the stream reports the failure and ends
/// instead of retrying, honouring the host profile preference.
pub fn stream(docker: Docker, auto_reconnect: bool) -> impl Stream<Item = EngineEvent> + Send + 'static {
    iced::stream::channel(64, move |mut output: mpsc::Sender<EngineEvent>| async move {
        // Number of consecutive failed (re)connection attempts. Reset to a
        // single failure once the stream delivers events again.
        let mut failures: u32 = 0;

        loop {
            if failures > 0 {
                if !auto_reconnect {
                    let _ = output
                        .send(EngineEvent::Status(EventStreamState::Failed(
                            "Connection lost. Automatic reconnect is disabled for this host.".to_string(),
                        )))
                        .await;
                    return;
                }
                let attempt = failures.min(6);
                let delay_secs = backoff_secs(attempt);
                let _ = output
                    .send(EngineEvent::Status(EventStreamState::Reconnecting {
                        attempt,
                        delay_secs,
                    }))
                    .await;
                tokio::time::sleep(Duration::from_secs(delay_secs)).await;

                if let Err(err) = docker.ping().await {
                    failures = (failures + 1).min(6);
                    let _ = output
                        .send(EngineEvent::Status(EventStreamState::Failed(format!(
                            "Docker engine unreachable: {err}"
                        ))))
                        .await;
                    continue;
                }

                let _ = output
                    .send(EngineEvent::Status(EventStreamState::Connected))
                    .await;
            }

            let options = EventsOptions::<String> {
                since: None,
                until: None,
                filters: HashMap::new(),
            };
            let mut events = docker.events(Some(options));
            let mut received_event = false;

            while let Some(item) = events.next().await {
                match item {
                    Ok(message) => {
                        received_event = true;
                        let action = message.action.unwrap_or_default();
                        if !LIFECYCLE_ACTIONS.contains(&action.as_str()) {
                            continue;
                        }

                        let actor=message.actor;
                        let id=actor.as_ref().and_then(|a|a.id.clone()).unwrap_or_default();
                        let name=actor.as_ref().and_then(|a|a.attributes.as_ref()).and_then(|attrs|attrs.get("name").cloned()).unwrap_or_else(||id.chars().take(12).collect());
                        let event = EngineEvent::Container(ContainerEvent { action,id,name });
                        if output.send(event).await.is_err() {
                            return;
                        }
                    }
                    Err(err) => {
                        let _ = output
                            .send(EngineEvent::Status(EventStreamState::Failed(format!(
                                "Event stream error: {err}"
                            ))))
                            .await;
                        break;
                    }
                }
            }

            // The stream ended (daemon restart, network drop, host switch...).
            // Escalate the backoff when even a successful `ping` cannot keep
            // the event stream alive, otherwise restart from 2 seconds.
            failures = if received_event {
                1
            } else {
                (failures + 1).max(1).min(6)
            };
        }
    })
}

fn backoff_secs(attempt: u32) -> u64 {
    match attempt {
        0 | 1 => 2,
        2 => 4,
        3 => 8,
        4 => 16,
        _ => 30,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_is_capped_at_thirty_seconds() {
        assert_eq!(backoff_secs(1), 2);
        assert_eq!(backoff_secs(2), 4);
        assert_eq!(backoff_secs(3), 8);
        assert_eq!(backoff_secs(4), 16);
        assert_eq!(backoff_secs(5), 30);
        assert_eq!(backoff_secs(100), 30);
    }
}
