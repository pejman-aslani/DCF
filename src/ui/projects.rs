use crate::locale::text;
use crate::app::Message;
use crate::docker::projects::ProjectLanguage;
use crate::docker::containers::ContainerInfo;
use crate::theme;
use iced::widget::{button, column, container, row, scrollable,  Space};
use iced::{Alignment, Element, Length};

#[derive(Default)]
pub struct ProjectsState {
    pub path: String, pub dockerfile: String, pub language: Option<ProjectLanguage>,
    pub name: String, pub image: String, pub build_args: String, pub ports: String,
    pub volumes: String, pub env: String, pub watch: bool,
    pub building: bool, pub logs: Vec<String>, pub error: Option<String>, pub notice: Option<String>,
    pub rebuild_id: Option<String>,
}

pub fn view<'a>(state: &'a ProjectsState, containers: &'a [ContainerInfo]) -> Element<'a, Message> {
    let header = row![column![text("Build from project").size(26).color(theme::palette().text_primary), text("Create a PROGRAM container from a local project directory.").size(13).color(theme::palette().text_muted)].spacing(4), Space::with_width(Length::Fill), button(text("Build & Run").size(13)).padding([9, 16]).style(theme::primary_button).on_press(Message::BuildProject)].align_y(Alignment::Center);
    let detect = row![button(text("Detect project").size(13)).padding([8, 12]).style(theme::secondary_button).on_press(Message::DetectProject), text(state.language.map(ProjectLanguage::label).unwrap_or("No project detected")).size(12).color(theme::palette().accent_cyan)].spacing(12).align_y(Alignment::Center);
    let form = column![
        field("PROJECT DIRECTORY", "e.g. /home/user/my-app", &state.path, Message::ProjectPathChanged),
        detect,
        field("DOCKERFILE PATH (relative to project)", "Dockerfile", &state.dockerfile, Message::ProjectDockerfileChanged),
        row![field("CONTAINER NAME", "my-program", &state.name, Message::ProjectNameChanged), field("IMAGE TAG", "dockforge/my-app:latest", &state.image, Message::ProjectImageChanged)].spacing(12),
        field("BUILD ARGUMENTS (KEY=VALUE, one per line)", "NODE_ENV=production", &state.build_args, Message::ProjectBuildArgsChanged),
        row![field("PORTS (host:container, comma separated)", "8080:3000", &state.ports, Message::ProjectPortsChanged), field("ENVIRONMENT (KEY=VALUE, one per line)", "APP_ENV=production", &state.env, Message::ProjectEnvChanged)].spacing(12),
        field("VOLUMES (host:container, comma separated)", "/host/data:/app/data", &state.volumes, Message::ProjectVolumesChanged),
        row![button(text(if state.watch { "Watch mode: on" } else { "Watch mode: off" }).size(13)).padding([8, 12]).style(theme::secondary_button).on_press(Message::ProjectWatchToggled), text("Rebuilds the PROGRAM container when source files change (checks every 5 seconds).").size(11).color(theme::palette().text_muted)].spacing(10).align_y(Alignment::Center),
    ].spacing(10);
    let mut output = column![text("BUILD OUTPUT").size(10).color(theme::palette().text_muted)].spacing(6);
    for line in state.logs.iter().rev().take(120).rev() { output = output.push(text(line).size(11).color(theme::palette().text_primary)); }
    if state.logs.is_empty() { output = output.push(text("Build logs will appear here.").size(12).color(theme::palette().text_muted)); }
    let mut body = column![header];
    let mut programs = column![text("EXISTING PROGRAM CONTAINERS").size(10).color(theme::palette().text_muted)].spacing(6);
    let program_list: Vec<_> = containers.iter().filter(|c|c.is_program).collect();
    if program_list.is_empty() { programs=programs.push(text("No PROGRAM containers found on this host.").size(11).color(theme::palette().text_muted)); }
    for container in program_list {
        programs=programs.push(row![column![text(&container.name).size(12).color(theme::palette().text_primary),text(&container.image).size(10).color(theme::palette().text_muted)].spacing(2),Space::with_width(Length::Fill),button(text("Load for rebuild").size(13)).padding([8, 12]).style(theme::secondary_button).on_press(Message::RebuildProgram(container.id.clone()))].align_y(Alignment::Center));
    }
    body=body.push(container(programs).padding(12).width(Length::Fill).style(theme::elevated_card));
    if let Some(error) = &state.error { body = body.push(banner(error, theme::palette().status_error)); }
    if let Some(notice) = &state.notice { body = body.push(banner(notice, theme::palette().status_running)); }
    body = body.push(form).push(container(scrollable(output).height(Length::Fixed(190.0))).padding(12).width(Length::Fill).style(theme::elevated_card));
    column![scrollable(body).height(Length::Fill)].spacing(12).padding(24).width(Length::Fill).height(Length::Fill).into()
}

fn field<'a>(label: &'static str, placeholder: &'static str, value: &'a str, on_input: impl Fn(String) -> Message + 'a) -> Element<'a, Message> {
    column![text(label).size(9).color(theme::palette().text_muted), crate::locale::text_input(placeholder, value).on_input(on_input).padding(8).style(theme::dark_input)].spacing(4).width(Length::Fill).into()
}
fn banner<'a>(value: &'a str, color: iced::Color) -> Element<'a, Message> { container(text(value).size(12).color(color)).padding(9).width(Length::Fill).style(theme::elevated_card).into() }
