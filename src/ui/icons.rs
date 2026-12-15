//! Centralised glyph set. Keeping icons in one place makes the interface
//! consistent and avoids the duplicated/ambiguous symbols that used to appear
//! in the sidebar.
//!
//! The set is intentionally complete even when a glyph is not referenced yet,
//! so the whole vocabulary stays documented in one place.
#![allow(dead_code)]

pub const DASHBOARD: &str = "▦";
pub const CONTAINERS: &str = "▤";
pub const IMAGES: &str = "◫";
pub const VOLUMES: &str = "◉";
pub const NETWORKS: &str = "⇄";
pub const PROJECTS: &str = "◧";
pub const AUDIT: &str = "≡";
pub const DEVELOPER: &str = "⌘";
pub const SETTINGS: &str = "⚙";

pub const ADD: &str = "+";
pub const REFRESH: &str = "↻";
pub const CLOSE: &str = "✕";
pub const CHECK: &str = "✓";
pub const PLAY: &str = "▶";
pub const STOP: &str = "■";
pub const PAUSE: &str = "‖";
pub const RESTART: &str = "↻";
pub const REMOVE: &str = "✕";

pub const DETAILS: &str = "ⓘ";
pub const LOGS: &str = "≡";
pub const TERMINAL: &str = "▮";
pub const CLONE: &str = "⧉";
pub const CONNECT: &str = "⤷";
pub const LOCK: &str = "⚿";
pub const BACKUP: &str = "↧";
pub const RESTORE: &str = "↥";
pub const IMPORT: &str = "↧";
pub const EXPORT: &str = "↥";
pub const PORTS: &str = "⇌";
pub const GROUP: &str = "❏";

pub const SEARCH: &str = "⌕";
pub const FILTER: &str = "≡";
pub const SORT: &str = "↕";
pub const GRID: &str = "▦";
pub const TABLE: &str = "☰";

pub const WARNING: &str = "⚠";
pub const HEALTH: &str = "♥";
pub const INFO: &str = "ⓘ";
pub const DOT: &str = "●";
pub const BULLET: &str = "•";

pub const CPU: &str = "▤";
pub const MEMORY: &str = "▥";
pub const DISK: &str = "▣";
pub const CLOCK: &str = "◷";
pub const IMAGE: &str = "◫";
pub const CONTAINER: &str = "▤";
pub const FOLDER: &str = "▰";
pub const DATABASE: &str = "▤";
pub const WEB: &str = "◍";
pub const COMPOSE: &str = "≡";
pub const LANGUAGE: &str = "Aa";
pub const APPEARANCE: &str = "◐";
pub const SWAP: &str = "⇄";
