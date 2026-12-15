pub mod charts;
pub mod components;
pub mod icons;
pub mod audit;
pub mod devtools;
pub mod containers;
pub mod dashboard;
pub mod images;
pub mod modals;
pub mod networks;
pub mod projects;
pub mod sidebar;
pub mod settings;
pub mod volumes;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavSection {
    Dashboard,
    Containers,
    Images,
    Volumes,
    Networks,
    Projects,
    Audit,
    Developer,
    Settings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionState {
    Connecting,
    Connected,
    Reconnecting(u32),
    Disconnected(String),
}
