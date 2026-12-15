use crate::theme;
use bollard::container::{LogOutput, LogsOptions};
use bollard::Docker;
use iced::Color;
use iced::futures::SinkExt;
use iced::futures::StreamExt;
use iced::futures::channel::mpsc;
use iced::futures::stream::Stream;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogTail {
    Lines100,
    Lines500,
    Lines2000,
    All,
}

impl LogTail {
    pub const ALL: [LogTail; 4] = [
        LogTail::Lines100,
        LogTail::Lines500,
        LogTail::Lines2000,
        LogTail::All,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Lines100 => "100",
            Self::Lines500 => "500",
            Self::Lines2000 => "2000",
            Self::All => "All",
        }
    }

    fn api_value(self) -> &'static str {
        match self {
            Self::Lines100 => "100",
            Self::Lines500 => "500",
            Self::Lines2000 => "2000",
            Self::All => "all",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFilter {
    All,
    Stdout,
    Stderr,
}

impl LogFilter {
    pub const ALL: [LogFilter; 3] = [LogFilter::All, LogFilter::Stdout, LogFilter::Stderr];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Stdout => "stdout",
            Self::Stderr => "stderr",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogSource {
    Stdout,
    Stderr,
    Console,
}

impl LogSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::Stdout => "out",
            Self::Stderr => "err",
            Self::Console => "log",
        }
    }

    pub fn passes(self, filter: LogFilter) -> bool {
        match filter {
            LogFilter::All => true,
            LogFilter::Stdout => self != LogSource::Stderr,
            LogFilter::Stderr => self == LogSource::Stderr,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LogLine {
    pub source: LogSource,
    /// Timestamp prefix (only populated when the timestamps option is enabled).
    pub timestamp: Option<String>,
    /// Message body with ANSI escape sequences stripped.
    pub plain: String,
    /// Pre-parsed colored fragments used by the log view.
    pub segments: Vec<AnsiSegment>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogSettings {
    pub tail: LogTail,
    pub timestamps: bool,
}

#[derive(Debug, Clone)]
pub enum LogEvent {
    Lines(Vec<LogLine>),
    Error(String),
    Ended,
}

/// A log event tagged with the container it belongs to. The tag lives in the
/// stream so the app can map the subscription without capturing state.
#[derive(Debug, Clone)]
pub struct TaggedLogEvent {
    pub id: String,
    pub event: LogEvent,
}

pub fn stream(
    docker: Docker,
    id: String,
    settings: LogSettings,
) -> impl Stream<Item = TaggedLogEvent> + Send + 'static {
    iced::stream::channel(256, move |mut output: mpsc::Sender<TaggedLogEvent>| async move {
        let options = LogsOptions::<String> {
            follow: true,
            stdout: true,
            stderr: true,
            since: 0,
            until: 0,
            timestamps: settings.timestamps,
            tail: settings.tail.api_value().to_string(),
        };

        let mut logs = docker.logs(&id, Some(options));

        while let Some(item) = logs.next().await {
            match item {
                Ok(output_line) => {
                    let (source, bytes) = match output_line {
                        LogOutput::StdErr { message } => (LogSource::Stderr, message),
                        LogOutput::StdOut { message } => (LogSource::Stdout, message),
                        LogOutput::Console { message } => (LogSource::Console, message),
                        LogOutput::StdIn { message } => (LogSource::Console, message),
                    };

                    let chunk = String::from_utf8_lossy(&bytes);
                    let lines = parse_chunk(source, &chunk, settings.timestamps);
                    if !lines.is_empty()
                        && output
                            .send(TaggedLogEvent {
                                id: id.clone(),
                                event: LogEvent::Lines(lines),
                            })
                            .await
                            .is_err()
                    {
                        return;
                    }
                }
                Err(err) => {
                    let _ = output
                        .send(TaggedLogEvent {
                            id: id.clone(),
                            event: LogEvent::Error(format!("Log stream error: {err}")),
                        })
                        .await;
                    return;
                }
            }
        }

        let _ = output
            .send(TaggedLogEvent {
                id: id.clone(),
                event: LogEvent::Ended,
            })
            .await;
    })
}

fn parse_chunk(source: LogSource, chunk: &str, timestamps: bool) -> Vec<LogLine> {
    chunk
        .lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            let (timestamp, text) = if timestamps {
                split_timestamp(line)
            } else {
                (None, line.to_string())
            };
            let segments = parse_ansi(&text);
            let plain = segments
                .iter()
                .map(|segment| segment.text.as_str())
                .collect::<String>();
            LogLine {
                source,
                timestamp,
                plain,
                segments,
            }
        })
        .collect()
}

fn split_timestamp(line: &str) -> (Option<String>, String) {
    if let Some((prefix, rest)) = line.split_once(' ')
        && let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(prefix)
    {
        return (Some(parsed.format("%H:%M:%S%.3f").to_string()), rest.to_string());
    }

    (None, line.to_string())
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct AnsiStyle {
    color: Option<Color>,
    bold: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnsiSegment {
    pub text: String,
    pub color: Option<Color>,
    pub bold: bool,
}

/// Parses SGR ANSI escapes into colored text segments and drops all other
/// control sequences (cursor movement, OSC titles, ...).
pub fn parse_ansi(input: &str) -> Vec<AnsiSegment> {
    let bytes = input.as_bytes();
    let mut segments: Vec<AnsiSegment> = Vec::new();
    let mut buffer = String::new();
    let mut style = AnsiStyle::default();
    let mut index = 0;

    while index < bytes.len() {
        let byte = bytes[index];

        if byte == 0x1b {
            flush_segment(&mut segments, &mut buffer, style);
            index += 1;
            if index >= bytes.len() {
                break;
            }

            match bytes[index] {
                b'[' => {
                    index += 1;
                    let start = index;
                    while index < bytes.len() && !(0x40..=0x7e).contains(&bytes[index]) {
                        index += 1;
                    }
                    if index < bytes.len() {
                        let final_byte = bytes[index];
                        let params = std::str::from_utf8(&bytes[start..index]).unwrap_or("");
                        if final_byte == b'm' {
                            apply_sgr(params, &mut style);
                        }
                        index += 1;
                    }
                }
                b']' => {
                    index += 1;
                    while index < bytes.len() {
                        if bytes[index] == 0x07 {
                            index += 1;
                            break;
                        }
                        if bytes[index] == 0x1b
                            && index + 1 < bytes.len()
                            && bytes[index + 1] == b'\\'
                        {
                            index += 2;
                            break;
                        }
                        index += 1;
                    }
                }
                _ => index += 1,
            }
        } else if byte == b'\r' {
            index += 1;
        } else if byte == b'\t' {
            buffer.push('\t');
            index += 1;
        } else if byte < 0x20 {
            index += 1;
        } else {
            let width = utf8_width(byte);
            let end = (index + width).min(bytes.len());
            buffer.push_str(std::str::from_utf8(&bytes[index..end]).unwrap_or("?"));
            index = end;
        }
    }

    flush_segment(&mut segments, &mut buffer, style);
    segments
}

#[allow(dead_code)] // exercised by the tests; kept for callers that only need plain text
pub fn strip_ansi(input: &str) -> String {
    parse_ansi(input)
        .into_iter()
        .map(|segment| segment.text)
        .collect()
}

fn flush_segment(segments: &mut Vec<AnsiSegment>, buffer: &mut String, style: AnsiStyle) {
    if buffer.is_empty() {
        return;
    }

    let text = std::mem::take(buffer);
    if let Some(last) = segments.last_mut()
        && last.color == style.color
        && last.bold == style.bold
    {
        last.text.push_str(&text);
        return;
    }

    segments.push(AnsiSegment {
        text,
        color: style.color,
        bold: style.bold,
    });
}

fn utf8_width(byte: u8) -> usize {
    if byte < 0x80 {
        1
    } else if byte >= 0xf0 {
        4
    } else if byte >= 0xe0 {
        3
    } else if byte >= 0xc0 {
        2
    } else {
        1
    }
}

fn apply_sgr(params: &str, style: &mut AnsiStyle) {
    let parts: Vec<&str> = params.split(';').collect();
    let mut index = 0;

    while index < parts.len() {
        let code = parts[index].parse::<u32>().unwrap_or(0);

        match code {
            0 => *style = AnsiStyle::default(),
            1 => style.bold = true,
            22 => style.bold = false,
            30..=37 => style.color = Some(basic_color(code - 30)),
            39 => style.color = None,
            90..=97 => style.color = Some(bright_color(code - 90)),
            38 => match parts.get(index + 1).copied() {
                Some("5") => {
                    if let Some(value) = parts.get(index + 2).and_then(|v| v.parse().ok()) {
                        style.color = Some(xterm_color(value));
                    }
                    index += 2;
                }
                Some("2") => {
                    let rgb = (
                        parts.get(index + 2).and_then(|v| v.parse::<u8>().ok()),
                        parts.get(index + 3).and_then(|v| v.parse::<u8>().ok()),
                        parts.get(index + 4).and_then(|v| v.parse::<u8>().ok()),
                    );
                    if let (Some(r), Some(g), Some(b)) = rgb {
                        style.color = Some(Color::from_rgb8(r, g, b));
                    }
                    index += 4;
                }
                _ => {}
            },
            _ => {}
        }

        index += 1;
    }
}

fn basic_color(index: u32) -> Color {
    match index {
        0 => Color::from_rgb8(107, 114, 128),
        1 => theme::palette().status_error,
        2 => theme::palette().status_running,
        3 => theme::palette().status_warning,
        4 => Color::from_rgb8(96, 165, 250),
        5 => Color::from_rgb8(192, 132, 252),
        6 => theme::palette().accent_cyan,
        _ => theme::palette().text_primary,
    }
}

fn bright_color(index: u32) -> Color {
    match index {
        0 => Color::from_rgb8(156, 163, 175),
        1 => Color::from_rgb8(252, 165, 165),
        2 => Color::from_rgb8(134, 239, 172),
        3 => Color::from_rgb8(253, 224, 71),
        4 => Color::from_rgb8(147, 197, 253),
        5 => Color::from_rgb8(216, 180, 254),
        6 => Color::from_rgb8(103, 232, 249),
        _ => Color::WHITE,
    }
}

fn xterm_color(index: u32) -> Color {
    if index < 8 {
        return basic_color(index);
    }
    if index < 16 {
        return bright_color(index - 8);
    }

    if index >= 232 {
        let level = 8 + (index - 232) * 10;
        let level = level.min(255) as u8;
        return Color::from_rgb8(level, level, level);
    }

    let index = index - 16;
    let r = index / 36;
    let g = (index % 36) / 6;
    let b = index % 6;
    let component = |value: u32| -> u8 {
        if value == 0 {
            0
        } else {
            (55 + value * 40) as u8
        }
    };

    Color::from_rgb8(component(r), component(g), component(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_colored_segments_and_resets() {
        let segments = parse_ansi("\x1b[32mok\x1b[0m plain");
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].text, "ok");
        assert_eq!(segments[0].color, Some(theme::palette().status_running));
        assert_eq!(segments[1].text, " plain");
        assert_eq!(segments[1].color, None);
    }

    #[test]
    fn merges_adjacent_segments_with_same_style() {
        let segments = parse_ansi("\x1b[31mred\x1b[31m more");
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].text, "red more");
    }

    #[test]
    fn strips_cursor_sequences_and_keeps_tabs() {
        assert_eq!(strip_ansi("a\x1b[2Kb\tc\x1b]0;title\x07d"), "ab\tcd");
    }

    #[test]
    fn supports_256_and_truecolor() {
        let segments = parse_ansi("\x1b[38;5;196mX\x1b[38;2;1;2;3mY");
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].color, Some(xterm_color(196)));
        assert_eq!(segments[1].color, Some(Color::from_rgb8(1, 2, 3)));
    }

    #[test]
    fn splits_rfc3339_timestamp_prefixes() {
        let (timestamp, text) = split_timestamp("2026-12-15T10:11:12.123456789Z hello world");
        assert_eq!(timestamp.as_deref(), Some("10:11:12.123"));
        assert_eq!(text, "hello world");

        let (none, raw) = split_timestamp("plain message");
        assert!(none.is_none());
        assert_eq!(raw, "plain message");
    }

    #[test]
    fn parses_chunks_into_lines() {
        let lines = parse_chunk(LogSource::Stdout, "one\ntwo\n", false);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[1].plain, "two");
    }
}
