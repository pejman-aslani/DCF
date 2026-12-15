use crate::app::Message;
use crate::config::{AppConfig, Language};
use crate::locale::{self, text};
use crate::theme;
use iced::widget::{button, column, container, row, Space};
use iced::{Alignment, Element, Length};

pub fn view(config: &AppConfig) -> Element<'_, Message> {
    let header=column![
        block_text("Settings",28,theme::palette().text_primary),
        block_text("Configure the DockForge workspace and appearance.",13,theme::palette().text_muted),
    ].spacing(5);

    let language_title=column![
        block_text("Language & typography",16,theme::palette().text_primary),
        block_text("Choose the interface language. Persian uses the bundled Noto Sans Arabic font for complete glyph coverage.",11,theme::palette().text_muted),
    ].spacing(4).width(Length::Fill);
    let language_icon=text("Aa").size(22).color(theme::palette().text_primary);
    let language_button=button(text("Change language").size(13)).padding([8, 14]).style(theme::secondary_button).on_press(Message::CycleLanguage);
    let language_header=if locale::is_rtl(){row![language_button,Space::with_width(Length::Fill),language_title,language_icon].spacing(14).align_y(Alignment::Center)}else{row![language_icon,language_title,Space::with_width(Length::Fill),language_button].spacing(14).align_y(Alignment::Center)};
    let language_value=row_value("Current language",language_name(config.language));
    let language=container(column![language_header,language_value].spacing(14)).padding(18).width(Length::Fill).style(theme::surface_card);

    let appearance_title=column![
        block_text("Appearance",16,theme::palette().text_primary),
        block_text("Switch the color theme without restarting the application.",11,theme::palette().text_muted),
    ].spacing(4).width(Length::Fill);
    let appearance_icon=text("◐").size(22).color(theme::palette().accent_indigo);
    let appearance_button=button(text("Change theme").size(13)).padding([8, 14]).style(theme::secondary_button).on_press(Message::CycleTheme);
    let appearance_header=if locale::is_rtl(){row![appearance_button,Space::with_width(Length::Fill),appearance_title,appearance_icon].spacing(14).align_y(Alignment::Center)}else{row![appearance_icon,appearance_title,Space::with_width(Length::Fill),appearance_button].spacing(14).align_y(Alignment::Center)};
    let appearance_value=row_value("Current theme",config.theme.label());
    let appearance=container(column![appearance_header,appearance_value].spacing(14)).padding(18).width(Length::Fill).style(theme::surface_card);

    column![header,language,appearance].spacing(18).padding(30).width(Length::Fill).align_x(if locale::is_rtl(){iced::alignment::Horizontal::Right}else{iced::alignment::Horizontal::Left}).into()
}

fn block_text<'a>(value:&'a str,size:u16,color:iced::Color)->iced::widget::Text<'a>{
    let item=text(value).size(size).color(color).width(Length::Fill);
    if locale::is_rtl(){item.align_x(iced::alignment::Horizontal::Right)}else{item}
}

fn row_value<'a>(label:&'a str,value:&'a str)->Element<'a,Message>{
    let label=text(label).size(12).color(theme::palette().text_muted);
    let value=text(value).size(13).color(theme::palette().text_primary);
    if locale::is_rtl(){row![value,Space::with_width(Length::Fill),label].align_y(Alignment::Center).into()}else{row![label,Space::with_width(Length::Fill),value].align_y(Alignment::Center).into()}
}

fn language_name(language: Language) -> &'static str {
    match language { Language::English => "English", Language::Persian => "فارسی", Language::Georgian => "ქართული" }
}
