// Hide the console window for release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod host_monitor;
mod locale;
mod config;
mod docker;
mod theme;
mod ui;

use app::DockForgeApp;
use iced::Size;

fn main() -> iced::Result {
    iced::application(DockForgeApp::title, DockForgeApp::update, DockForgeApp::view)
        .theme(DockForgeApp::theme)
        .subscription(DockForgeApp::subscription)
        .window_size(Size::new(1280.0, 820.0))
        .run_with(DockForgeApp::new)
}
