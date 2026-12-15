use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug,Clone,Copy,Serialize,Deserialize,PartialEq,Eq,Default)]
pub enum Language { #[default] English, Persian, Georgian }
impl Language { pub fn next(self)->Self { match self {Self::English=>Self::Persian,Self::Persian=>Self::Georgian,Self::Georgian=>Self::English} } }

#[derive(Debug,Clone,Copy,Serialize,Deserialize,PartialEq,Eq,Default)]
pub enum ThemeVariant { #[default] DarkSlate, Nord, TokyoNight, HighContrastLight }
impl ThemeVariant { pub fn next(self)->Self {match self{Self::DarkSlate=>Self::Nord,Self::Nord=>Self::TokyoNight,Self::TokyoNight=>Self::HighContrastLight,Self::HighContrastLight=>Self::DarkSlate}} pub fn label(self)->&'static str{match self{Self::DarkSlate=>"Dark Slate",Self::Nord=>"Nord",Self::TokyoNight=>"Tokyo Night",Self::HighContrastLight=>"High Contrast Light"}} }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum DockerEndpoint {
    LocalSocket {
        path: PathBuf,
    },
    Tcp {
        url: String,
    },
    Tls {
        url: String,
        ca_path: PathBuf,
        cert_path: PathBuf,
        key_path: PathBuf,
    },
    Ssh {
        user: String,
        host: String,
        port: u16,
        identity_file: Option<PathBuf>,
        remote_socket: String,
    },
}

impl DockerEndpoint {
    pub fn display_uri(&self) -> String {
        match self {
            Self::LocalSocket { path } => format!("unix://{}", path.display()),
            Self::Tcp { url } => url.clone(),
            Self::Tls { url, .. } => url.clone(),
            Self::Ssh {
                user, host, port, ..
            } => format!("ssh://{user}@{host}:{port}"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HostProfile {
    pub id: String,
    pub name: String,
    pub endpoint: DockerEndpoint,
    pub auto_reconnect: bool,
}

impl HostProfile {
    pub fn local_default() -> Self {
        let socket_path = detect_local_socket();
        Self {
            id: "local".to_string(),
            name: "Local Docker".to_string(),
            endpoint: DockerEndpoint::LocalSocket { path: socket_path },
            auto_reconnect: true,
        }
    }

    pub fn new(name: String, endpoint: DockerEndpoint, auto_reconnect: bool) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name,
            endpoint,
            auto_reconnect,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub active_host_id: String,
    pub hosts: Vec<HostProfile>,
    #[serde(default)]
    pub container_groups: HashMap<String,String>,
    #[serde(default)] pub language:Language,
    #[serde(default)] pub theme:ThemeVariant,
}

impl Default for AppConfig {
    fn default() -> Self {
        let local = HostProfile::local_default();
        let active_host_id = local.id.clone();
        Self {
            active_host_id,
            hosts: vec![local],
            container_groups: HashMap::new(),
            language:Language::English,
            theme:ThemeVariant::DarkSlate,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        if let Some(proj) = ProjectDirs::from("io", "dockforge", "dockforge") {
            proj.config_dir().join("config.toml")
        } else {
            PathBuf::from("dockforge-config.toml")
        }
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(content) = fs::read_to_string(&path)
            && let Ok(mut cfg) = toml::from_str::<AppConfig>(&content)
        {
            if cfg.hosts.is_empty() {
                let local = HostProfile::local_default();
                cfg.active_host_id = local.id.clone();
                cfg.hosts.push(local);
            }
            return cfg;
        }
        let default_cfg = Self::default();
        let _ = default_cfg.save();
        default_cfg
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {e}"))?;
        }
        let content =
            toml::to_string_pretty(self).map_err(|e| format!("Failed to serialize config: {e}"))?;
        fs::write(&path, content).map_err(|e| format!("Failed to write config: {e}"))
    }

    pub fn active_host(&self) -> Option<&HostProfile> {
        self.hosts
            .iter()
            .find(|h| h.id == self.active_host_id)
            .or_else(|| self.hosts.first())
    }
}

pub fn detect_local_socket() -> PathBuf {
    let default_sock = PathBuf::from("/var/run/docker.sock");
    if default_sock.exists() {
        return default_sock;
    }
    if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR") {
        let rootless = PathBuf::from(runtime_dir).join("docker.sock");
        if rootless.exists() {
            return rootless;
        }
    }
    default_sock
}
