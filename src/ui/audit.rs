use crate::locale::text;
use crate::app::Message;
use crate::docker::audit::{AuditEntry,ExportFormat,FileChange};
use crate::docker::containers::ContainerInfo;
use crate::theme;
use iced::widget::{button,column,container,row,scrollable,Space};
use iced::{Alignment,Element,Length};

#[derive(Default)]
pub struct AuditState { pub entries:Vec<AuditEntry>,pub changes:Vec<FileChange>,pub diff_name:String,pub loading:bool,pub diff_loading:bool,pub error:Option<String>,pub notice:Option<String> }

pub fn view<'a>(state:&'a AuditState,containers:&'a [ContainerInfo])->Element<'a,Message>{
    let header=row![column![text("Audit & Changes").size(26).color(theme::palette().text_primary),text(format!("{} recorded container changes",state.entries.len())).size(13).color(theme::palette().text_muted)].spacing(4),Space::with_width(Length::Fill),button(text("Markdown").size(13)).padding([8, 12]).style(theme::secondary_button).on_press(Message::ExportAudit(ExportFormat::Markdown)),button(text("JSON").size(13)).padding([8, 12]).style(theme::secondary_button).on_press(Message::ExportAudit(ExportFormat::Json)),button(text("CSV").size(13)).padding([8, 12]).style(theme::secondary_button).on_press(Message::ExportAudit(ExportFormat::Csv)),button(text("Refresh").size(13)).padding([8, 12]).style(theme::secondary_button).on_press(Message::RefreshAudit)].spacing(8).align_y(Alignment::Center);
    let mut body=column![].spacing(12);
    if let Some(err)=&state.error{body=body.push(banner(err,theme::palette().status_error));}
    if let Some(note)=&state.notice{body=body.push(banner(note,theme::palette().status_running));}
    let mut diffs=column![text("FILESYSTEM DIFF").size(10).color(theme::palette().text_muted)].spacing(6);
    if state.diff_loading{diffs=diffs.push(text("Loading Docker container diff…").size(11).color(theme::palette().accent_cyan));}
    else if state.diff_name.is_empty(){diffs=diffs.push(text("Choose a container below to inspect added, changed, and deleted paths.").size(11).color(theme::palette().text_muted));}
    else if state.changes.is_empty(){diffs=diffs.push(text(format!("No filesystem changes found for {}.",state.diff_name)).size(11).color(theme::palette().text_muted));}
    for change in &state.changes {diffs=diffs.push(row![badge(&change.kind),text(&change.path).size(11).font(iced::Font::MONOSPACE).color(theme::palette().text_primary)].spacing(8));}
    body=body.push(container(diffs).padding(12).width(Length::Fill).style(theme::elevated_card));
    let mut targets=column![text("INSPECT A CONTAINER").size(10).color(theme::palette().text_muted)].spacing(6);
    if containers.is_empty(){targets=targets.push(text("No containers available on this host.").size(11).color(theme::palette().text_muted));}
    for c in containers {targets=targets.push(row![column![text(&c.name).size(12).color(theme::palette().text_primary),text(&c.image).size(10).color(theme::palette().text_muted)].spacing(2),Space::with_width(Length::Fill),button(text("Filesystem diff").size(13)).padding([8, 12]).style(theme::secondary_button).on_press(Message::InspectContainerDiff{id:c.id.clone(),name:c.name.clone()})].align_y(Alignment::Center));}
    body=body.push(container(scrollable(targets).height(Length::Fixed(150.0))).padding(12).width(Length::Fill).style(theme::elevated_card));
    let mut history=column![text("CHANGE HISTORY").size(10).color(theme::palette().text_muted)].spacing(5);
    if state.loading{history=history.push(text("Loading audit history…").size(11).color(theme::palette().accent_cyan));}
    else if state.entries.is_empty(){history=history.push(text("No changes recorded yet. DockForge records lifecycle events and configuration changes while connected.").size(11).color(theme::palette().text_muted));}
    for entry in state.entries.iter().rev().take(250){history=history.push(container(row![column![row![text(&entry.container_name).size(12).color(theme::palette().text_primary),badge(&entry.category)].spacing(8),text(&entry.summary).size(11).color(theme::palette().text_muted)].spacing(3).width(Length::Fill),text(&entry.timestamp).size(9).color(theme::palette().text_muted)].spacing(8).align_y(Alignment::Center)).padding(8).width(Length::Fill).style(theme::surface_card));}
    body=body.push(scrollable(history).height(Length::Fill));
    column![header,scrollable(body).height(Length::Fill)].spacing(14).padding(24).width(Length::Fill).height(Length::Fill).into()
}

fn badge(value:&str)->Element<'_,Message>{container(text(value).size(9).color(theme::palette().accent_cyan)).padding([3,7]).style(theme::elevated_card).into()}
fn banner<'a>(value:&'a str,color:iced::Color)->Element<'a,Message>{container(text(value).size(11).color(color)).padding(8).width(Length::Fill).style(theme::elevated_card).into()}
