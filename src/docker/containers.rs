use bollard::container::{
    InspectContainerOptions, ListContainersOptions, RemoveContainerOptions,
    RestartContainerOptions, StartContainerOptions, StopContainerOptions,
    UpdateContainerOptions,
};
use bollard::models::{HealthStatusEnum, RestartPolicy, RestartPolicyNameEnum};
use bollard::Docker;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerState {
    Running,
    Paused,
    Restarting,
    Created,
    Exited,
    Dead,
    Removing,
    Unknown,
}

impl ContainerState {
    pub fn from_api(state: Option<&str>) -> Self {
        match state.unwrap_or_default().to_ascii_lowercase().as_str() {
            "running" => Self::Running,
            "paused" => Self::Paused,
            "restarting" => Self::Restarting,
            "created" => Self::Created,
            "exited" => Self::Exited,
            "dead" => Self::Dead,
            "removing" => Self::Removing,
            _ => Self::Unknown,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Running => "RUNNING",
            Self::Paused => "PAUSED",
            Self::Restarting => "RESTARTING",
            Self::Created => "CREATED",
            Self::Exited => "EXITED",
            Self::Dead => "DEAD",
            Self::Removing => "REMOVING",
            Self::Unknown => "UNKNOWN",
        }
    }

    /// Containers that currently hold resources and should be sampled.
    pub fn is_active(self) -> bool {
        matches!(self, Self::Running | Self::Paused | Self::Restarting)
    }

    pub fn is_running(self) -> bool {
        matches!(self, Self::Running | Self::Restarting)
    }

    pub fn can_start(self) -> bool {
        matches!(self, Self::Exited | Self::Created | Self::Dead | Self::Unknown)
    }

    pub fn can_stop(self) -> bool {
        matches!(self, Self::Running | Self::Restarting | Self::Paused)
    }

    pub fn can_pause(self) -> bool {
        matches!(self, Self::Running)
    }

    pub fn can_unpause(self) -> bool {
        matches!(self, Self::Paused)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    Healthy,
    Unhealthy,
    Starting,
    None,
}

impl Health {
    pub fn from_status(status: &str) -> Self {
        let lower = status.to_ascii_lowercase();
        if lower.contains("(unhealthy)") {
            Self::Unhealthy
        } else if lower.contains("(healthy)") {
            Self::Healthy
        } else if lower.contains("(health: starting)") || lower.contains("(starting)") {
            Self::Starting
        } else {
            Self::None
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Healthy => "HEALTHY",
            Self::Unhealthy => "UNHEALTHY",
            Self::Starting => "STARTING",
            Self::None => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortMapping {
    pub private: u16,
    pub public: Option<u16>,
}

impl PortMapping {
    pub fn label(&self) -> String {
        match self.public {
            Some(public) => format!("{public}:{}", self.private),
            None => format!("{}", self.private),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ContainerInfo {
    pub id: String,
    pub name: String,
    pub image: String,
    pub command: String,
    pub state: ContainerState,
    pub status: String,
    pub health: Health,
    pub ports: Vec<PortMapping>,
    pub is_program: bool,
    /// Local project directory this container was built from, when known.
    pub source_path: Option<String>,
    pub source_dockerfile: Option<String>,
    pub source_build_args: Option<String>,
    pub source_image: Option<String>,
    pub group: Option<String>,
}

impl ContainerInfo {
    pub fn short_id(&self) -> &str {
        &self.id[..self.id.len().min(12)]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerOp {
    Start,
    Stop,
    Shutdown,
    Restart,
    Pause,
    Unpause,
    Remove,
}

impl ContainerOp {
    pub fn verb(self) -> &'static str {
        match self {
            Self::Start => "Starting",
            Self::Stop => "Stopping",
            Self::Shutdown => "Gracefully shutting down",
            Self::Restart => "Restarting",
            Self::Pause => "Pausing",
            Self::Unpause => "Resuming",
            Self::Remove => "Removing",
        }
    }

    pub fn failed_label(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Shutdown => "shutdown",
            Self::Restart => "restart",
            Self::Pause => "pause",
            Self::Unpause => "unpause",
            Self::Remove => "remove",
        }
    }
}

pub async fn list(docker: &Docker) -> Result<Vec<ContainerInfo>, String> {
    let options = ListContainersOptions::<String> {
        all: true,
        limit: None,
        size: false,
        filters: HashMap::new(),
    };

    let summaries = docker
        .list_containers(Some(options))
        .await
        .map_err(|e| format!("Failed to list containers: {e}"))?;

    let mut containers: Vec<ContainerInfo> = summaries
        .into_iter()
        .map(|summary| {
            let status = summary.status.unwrap_or_default();
            let state = ContainerState::from_api(summary.state.as_deref());
            let name = summary
                .names
                .and_then(|names| names.into_iter().next())
                .map(|name| name.trim_start_matches('/').to_string())
                .unwrap_or_else(|| "unnamed".to_string());
            let id = summary.id.unwrap_or_default();
            let is_program = summary.labels.as_ref().and_then(|labels| labels.get("io.dockforge.kind")).map(String::as_str)==Some("PROGRAM");
            let source_path = summary.labels.as_ref().and_then(|labels| labels.get("io.dockforge.project_path").cloned()).filter(|value| !value.trim().is_empty());
            let source_dockerfile = summary.labels.as_ref().and_then(|labels| labels.get("io.dockforge.dockerfile_path").cloned()).filter(|value| !value.trim().is_empty());
            let source_build_args = summary.labels.as_ref().and_then(|labels| labels.get("io.dockforge.build_args").cloned());
            let source_image = summary.labels.as_ref().and_then(|labels| labels.get("io.dockforge.image_tag").cloned()).filter(|value| !value.trim().is_empty());
            let group = summary.labels.as_ref().and_then(|labels|labels.get("io.dockforge.group").cloned());

            let mut ports: Vec<PortMapping> = summary
                .ports
                .unwrap_or_default()
                .into_iter()
                .map(|port| PortMapping {
                    private: port.private_port,
                    public: port.public_port,
                })
                .collect();
            ports.sort_by_key(|p| (p.private, p.public));
            ports.dedup();

            ContainerInfo {
                id,
                name,
                image: summary.image.unwrap_or_else(|| "-".to_string()),
                command: summary.command.unwrap_or_default(),
                state,
                health: Health::from_status(&status),
                status,
                ports,
                is_program,
                source_path,
                source_dockerfile,
                source_build_args,
                source_image,
                group,
            }
        })
        .collect();

    containers.sort_by(|a, b| {
        b.state
            .is_active()
            .cmp(&a.state.is_active())
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(containers)
}

pub async fn perform(docker: &Docker, id: &str, op: ContainerOp) -> Result<(), String> {
    let result = match op {
        ContainerOp::Start => {
            docker
                .start_container(id, None::<StartContainerOptions<String>>)
                .await
        }
        ContainerOp::Stop => {
            docker
                .stop_container(id, Some(StopContainerOptions { t: 10 }))
                .await
        }
        ContainerOp::Shutdown => docker.stop_container(id,Some(StopContainerOptions{t:30})).await,
        ContainerOp::Restart => {
            docker
                .restart_container(id, Some(RestartContainerOptions { t: 10 }))
                .await
        }
        ContainerOp::Pause => docker.pause_container(id).await,
        ContainerOp::Unpause => docker.unpause_container(id).await,
        ContainerOp::Remove => {
            docker
                .remove_container(
                    id,
                    Some(RemoveContainerOptions {
                        force: true,
                        v: false,
                        link: false,
                    }),
                )
                .await
        }
    };

    result.map_err(|e| format!("Failed to {} container: {e}", op.failed_label()))
}


// ---------------------------------------------------------------------------
// Detailed inspection, restart policy & healthcheck
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestartPolicyKind {
    No,
    Always,
    UnlessStopped,
    OnFailure,
}

impl RestartPolicyKind {
    pub const ALL: [RestartPolicyKind; 4] = [
        RestartPolicyKind::No,
        RestartPolicyKind::Always,
        RestartPolicyKind::UnlessStopped,
        RestartPolicyKind::OnFailure,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::No => "no",
            Self::Always => "always",
            Self::UnlessStopped => "unless-stopped",
            Self::OnFailure => "on-failure",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::No => "Never restart automatically.",
            Self::Always => "Restart whenever the container stops, including manual stops.",
            Self::UnlessStopped => "Restart unless explicitly stopped by the user.",
            Self::OnFailure => "Restart only when the process exits with a non-zero code.",
        }
    }

    pub fn from_api(policy: Option<&RestartPolicy>) -> Self {
        match policy.and_then(|p| p.name) {
            Some(RestartPolicyNameEnum::ALWAYS) => Self::Always,
            Some(RestartPolicyNameEnum::UNLESS_STOPPED) => Self::UnlessStopped,
            Some(RestartPolicyNameEnum::ON_FAILURE) => Self::OnFailure,
            _ => Self::No,
        }
    }

    fn to_api(self) -> RestartPolicyNameEnum {
        match self {
            Self::No => RestartPolicyNameEnum::NO,
            Self::Always => RestartPolicyNameEnum::ALWAYS,
            Self::UnlessStopped => RestartPolicyNameEnum::UNLESS_STOPPED,
            Self::OnFailure => RestartPolicyNameEnum::ON_FAILURE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestartPolicyInfo {
    pub kind: RestartPolicyKind,
    pub maximum_retry_count: i64,
    pub restart_count: i64,
}

impl RestartPolicyInfo {
    /// Heuristic for a container stuck in a restart loop.
    pub fn looks_like_crash_loop(&self, state: ContainerState) -> bool {
        state == ContainerState::Restarting
            || (self.kind != RestartPolicyKind::No && self.restart_count >= 3)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthProbe {
    pub start: String,
    pub exit_code: i64,
    pub output: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthcheckInfo {
    pub status: Health,
    pub failing_streak: i64,
    pub test: Vec<String>,
    pub interval_ns: Option<i64>,
    pub timeout_ns: Option<i64>,
    pub start_period_ns: Option<i64>,
    pub retries: Option<i64>,
    pub checks: Vec<HealthProbe>,
}

impl HealthcheckInfo {
    pub fn test_label(&self) -> String {
        match self.test.as_slice() {
            [] => "(inherited from image)".to_string(),
            [only] if only.eq_ignore_ascii_case("none") => "disabled".to_string(),
            [kind, rest @ ..] if kind.eq_ignore_ascii_case("cmd-shell") => rest.join(" "),
            [kind, rest @ ..] if kind.eq_ignore_ascii_case("cmd") => rest.join(" "),
            other => other.join(" "),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortBindingInfo {
    pub container_port: String,
    pub host_ip: String,
    pub host_port: Option<String>,
}

impl PortBindingInfo {
    pub fn label(&self) -> String {
        match &self.host_port {
            Some(port) => {
                if self.host_ip.is_empty() || self.host_ip == "0.0.0.0" || self.host_ip == "::" {
                    format!("{port}:{}", self.container_port)
                } else {
                    format!("{}:{port}:{}", self.host_ip, self.container_port)
                }
            }
            None => self.container_port.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MountInfo {
    pub kind: String,
    pub name: Option<String>,
    pub source: String,
    pub destination: String,
    pub read_write: bool,
}

#[derive(Debug, Clone)]
pub struct ContainerDetail {
    pub id: String,
    pub name: String,
    pub image: String,
    pub command: String,
    pub state: ContainerState,
    pub exit_code: i64,
    pub pid: i64,
    pub started_at: Option<String>,
    pub network_mode: String,
    pub env: Vec<String>,
    pub ports: Vec<PortBindingInfo>,
    pub mounts: Vec<MountInfo>,
    pub restart: RestartPolicyInfo,
    pub healthcheck: Option<HealthcheckInfo>,
}

impl ContainerDetail {
    pub fn short_id(&self) -> &str {
        &self.id[..self.id.len().min(12)]
    }

    pub fn is_crash_loop(&self) -> bool {
        self.restart.looks_like_crash_loop(self.state)
            || self
                .healthcheck
                .as_ref()
                .map(|h| h.status == Health::Unhealthy)
                .unwrap_or(false)
    }
}

impl Health {
    pub fn from_health_status(status: Option<HealthStatusEnum>) -> Self {
        match status {
            Some(HealthStatusEnum::HEALTHY) => Self::Healthy,
            Some(HealthStatusEnum::UNHEALTHY) => Self::Unhealthy,
            Some(HealthStatusEnum::STARTING) => Self::Starting,
            _ => Self::None,
        }
    }
}

pub async fn inspect(docker: &Docker, id: &str) -> Result<ContainerDetail, String> {
    let inspect = docker
        .inspect_container(id, None::<InspectContainerOptions>)
        .await
        .map_err(|e| format!("Failed to inspect container: {e}"))?;

    let state = inspect
        .state
        .as_ref()
        .map(|s| ContainerState::from_api(s.status.map(|v| v.to_string()).as_deref()))
        .unwrap_or(ContainerState::Unknown);

    let config = inspect.config;
    let host_config = inspect.host_config;

    let command = {
        let path = inspect.path.unwrap_or_default();
        let args = inspect.args.unwrap_or_default();
        if args.is_empty() {
            path
        } else {
            format!("{path} {}", args.join(" "))
        }
    };

    let health_status = inspect
        .state
        .as_ref()
        .and_then(|s| s.health.as_ref())
        .and_then(|h| h.status);

    let health_log = inspect
        .state
        .as_ref()
        .and_then(|s| s.health.as_ref())
        .and_then(|h| h.log.clone())
        .unwrap_or_default();

    let failing_streak = inspect
        .state
        .as_ref()
        .and_then(|s| s.health.as_ref())
        .and_then(|h| h.failing_streak)
        .unwrap_or(0);

    let healthcheck_config = config.as_ref().and_then(|c| c.healthcheck.clone());

    let healthcheck = if healthcheck_config.is_some() || !health_log.is_empty() {
        let checks: Vec<HealthProbe> = health_log
            .iter()
            .rev()
            .take(5)
            .map(|entry| HealthProbe {
                start: entry
                    .start
                    .map(|date| date.to_string())
                    .unwrap_or_default(),
                exit_code: entry.exit_code.unwrap_or(0),
                output: entry.output.clone().unwrap_or_default(),
            })
            .collect();

        Some(HealthcheckInfo {
            status: Health::from_health_status(health_status),
            failing_streak,
            test: healthcheck_config
                .as_ref()
                .and_then(|c| c.test.clone())
                .unwrap_or_default(),
            interval_ns: healthcheck_config.as_ref().and_then(|c| c.interval),
            timeout_ns: healthcheck_config.as_ref().and_then(|c| c.timeout),
            start_period_ns: healthcheck_config.as_ref().and_then(|c| c.start_period),
            retries: healthcheck_config.as_ref().and_then(|c| c.retries),
            checks,
        })
    } else {
        None
    };

    let restart_policy = host_config
        .as_ref()
        .and_then(|h| h.restart_policy.as_ref());
    let restart = RestartPolicyInfo {
        kind: RestartPolicyKind::from_api(restart_policy),
        maximum_retry_count: restart_policy
            .and_then(|p| p.maximum_retry_count)
            .unwrap_or(0),
        restart_count: inspect.restart_count.unwrap_or(0),
    };

    let mut ports: Vec<PortBindingInfo> = host_config
        .as_ref()
        .and_then(|h| h.port_bindings.clone())
        .unwrap_or_default()
        .into_iter()
        .map(|(container_port, bindings)| {
            let binding = bindings
                .and_then(|list| list.into_iter().next())
                .unwrap_or_default();
            PortBindingInfo {
                container_port,
                host_ip: binding.host_ip.unwrap_or_default(),
                host_port: binding.host_port,
            }
        })
        .collect();
    ports.sort_by(|a, b| a.container_port.cmp(&b.container_port));

    let mounts = inspect
        .mounts
        .unwrap_or_default()
        .into_iter()
        .map(|mount| MountInfo {
            kind: mount.typ.map(|t| t.to_string()).unwrap_or_default(),
            name: mount.name,
            source: mount.source.unwrap_or_default(),
            destination: mount.destination.unwrap_or_default(),
            read_write: mount.rw.unwrap_or(true),
        })
        .collect();

    let name = inspect
        .name
        .map(|n| n.trim_start_matches('/').to_string())
        .unwrap_or_else(|| "unnamed".to_string());

    Ok(ContainerDetail {
        id: inspect.id.unwrap_or_default(),
        name,
        image: config
            .as_ref()
            .and_then(|c| c.image.clone())
            .or(inspect.image)
            .unwrap_or_else(|| "-".to_string()),
        command,
        state,
        exit_code: inspect
            .state
            .as_ref()
            .and_then(|s| s.exit_code)
            .unwrap_or(0),
        pid: inspect.state.as_ref().and_then(|s| s.pid).unwrap_or(0),
        started_at: inspect.state.as_ref().and_then(|s| s.started_at.clone()),
        network_mode: host_config
            .as_ref()
            .and_then(|h| h.network_mode.clone())
            .unwrap_or_else(|| "default".to_string()),
        env: config
            .as_ref()
            .and_then(|c| c.env.clone())
            .unwrap_or_default(),
        ports,
        mounts,
        restart,
        healthcheck,
    })
}

pub async fn update_restart_policy(
    docker: &Docker,
    id: &str,
    kind: RestartPolicyKind,
    maximum_retry_count: i64,
) -> Result<(), String> {
    let options = UpdateContainerOptions::<String> {
        restart_policy: Some(RestartPolicy {
            name: Some(kind.to_api()),
            maximum_retry_count: Some(maximum_retry_count.max(0)),
        }),
        ..Default::default()
    };

    docker
        .update_container(id, options)
        .await
        .map_err(|e| format!("Failed to update restart policy: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_container_states() {
        assert_eq!(ContainerState::from_api(Some("running")), ContainerState::Running);
        assert_eq!(ContainerState::from_api(Some("paused")), ContainerState::Paused);
        assert_eq!(ContainerState::from_api(Some("Exited")), ContainerState::Exited);
        assert_eq!(ContainerState::from_api(Some("restarting")), ContainerState::Restarting);
        assert_eq!(ContainerState::from_api(None), ContainerState::Unknown);
        assert_eq!(ContainerState::from_api(Some("weird")), ContainerState::Unknown);
    }

    #[test]
    fn detects_health_from_status_line() {
        assert_eq!(Health::from_status("Up 3 hours (healthy)"), Health::Healthy);
        assert_eq!(Health::from_status("Up 2 minutes (unhealthy)"), Health::Unhealthy);
        assert_eq!(
            Health::from_status("Up 5 seconds (health: starting)"),
            Health::Starting
        );
        assert_eq!(Health::from_status("Up 3 hours"), Health::None);
        assert_eq!(Health::from_status("Exited (0) 2 hours ago"), Health::None);
    }

    #[test]
    fn operation_availability_tracks_state() {
        assert!(ContainerState::Running.can_stop());
        assert!(ContainerState::Paused.can_unpause());
        assert!(!ContainerState::Running.can_start());
        assert!(ContainerState::Exited.can_start());
        assert!(ContainerState::Paused.is_active());
        assert!(!ContainerState::Exited.is_active());
    }

    #[test]
    fn port_label_prefers_host_mapping() {
        let mapped = PortMapping {
            private: 80,
            public: Some(8080),
        };
        let exposed = PortMapping {
            private: 5432,
            public: None,
        };
        assert_eq!(mapped.label(), "8080:80");
        assert_eq!(exposed.label(), "5432");
    }
    #[test]
    fn restart_policy_round_trips() {
        assert_eq!(
            RestartPolicyKind::from_api(Some(&RestartPolicy {
                name: Some(RestartPolicyNameEnum::ALWAYS),
                maximum_retry_count: Some(3),
            })),
            RestartPolicyKind::Always
        );
        assert_eq!(RestartPolicyKind::from_api(None), RestartPolicyKind::No);
        assert_eq!(RestartPolicyKind::OnFailure.label(), "on-failure");
    }

    #[test]
    fn crash_loop_detection_uses_state_and_restart_count() {
        let info = RestartPolicyInfo {
            kind: RestartPolicyKind::Always,
            maximum_retry_count: 0,
            restart_count: 4,
        };
        assert!(info.looks_like_crash_loop(ContainerState::Exited));
        assert!(info.looks_like_crash_loop(ContainerState::Restarting));

        let fresh = RestartPolicyInfo {
            restart_count: 1,
            ..info
        };
        assert!(!fresh.looks_like_crash_loop(ContainerState::Running));
    }

    #[test]
    fn healthcheck_test_label_handles_cmd_forms() {
        let info = HealthcheckInfo {
            status: Health::Healthy,
            failing_streak: 0,
            test: vec!["CMD-SHELL".into(), "curl -f http://localhost".into()],
            interval_ns: None,
            timeout_ns: None,
            start_period_ns: None,
            retries: None,
            checks: Vec::new(),
        };
        assert_eq!(info.test_label(), "curl -f http://localhost");

        let inherited = HealthcheckInfo {
            test: Vec::new(),
            ..info
        };
        assert_eq!(inherited.test_label(), "(inherited from image)");
    }

}
