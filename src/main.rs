mod bitrate;
mod encoder;
mod probe;
mod theme;
mod timeline;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use iced::widget::{
    button, checkbox, column, container, pick_list, progress_bar, row, scrollable, slider, text,
    text_input, Space,
};
use iced::{
    event, window, Alignment, Color, Element, Event, Font, Length, Size, Subscription, Task,
};
use tokio::io::{AsyncBufReadExt, BufReader};

use bitrate::{calculate_bitrate_plan, format_timecode, format_timecode_short, parse_timecode};
use encoder::{
    build_ffmpeg_args, detect_encoders, parse_progress_line, suggested_output_path, ExportMode,
    ExportOptions, VideoEncoder,
};
use probe::{check_ffmpeg_available, probe_media, MediaInfo};
use timeline::{Timeline, TimelineEvent};

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use encoder::CREATE_NO_WINDOW;

fn main() -> iced::Result {
    iced::application(
        "ClipCut v0.2 — Estudio de Recorte y Compresión Inteligente",
        update,
        view,
    )
    .theme(|_| theme::studio_theme())
    .default_font(Font::with_name("Fira Sans"))
    .subscription(subscription)
    .window(window::Settings {
        size: Size::new(980.0, 740.0),
        min_size: Some(Size::new(880.0, 640.0)),
        ..Default::default()
    })
    .run_with(ClipCut::new)
}

#[derive(Debug, Clone, Copy)]
enum QuickTrim {
    Full,
    First30,
    Last30,
    MiddleHalf,
}

#[derive(Debug, Clone)]
enum Message {
    PickFile,
    FileSelected(Option<PathBuf>),
    EventOccurred(Event),
    TimelineChanged(TimelineEvent),
    StartSliderChanged(f64),
    EndSliderChanged(f64),
    StartChanged(String),
    EndChanged(String),
    NudgeStart(f64),
    NudgeEnd(f64),
    ApplyQuickTrim(QuickTrim),
    CustomMbChanged(String),
    ModeSelected(ExportMode),
    EncoderSelected(VideoEncoder),
    MuteAudioToggled(bool),
    Cap30FpsToggled(bool),
    RunExport,
    ExportFinished(Result<PathBuf, String>),
    ProgressTick,
    OpenVideo,
    OpenOutputFolder,
    RecheckFfmpeg,
}

struct ClipCut {
    ffmpeg_ok: bool,
    encoders: Vec<VideoEncoder>,
    selected_encoder: VideoEncoder,
    mode: ExportMode,
    mute_audio: bool,
    cap_30fps: bool,
    media: Option<MediaInfo>,
    is_drag_hovered: bool,
    start_secs: f64,
    end_secs: f64,
    start_input: String,
    end_input: String,
    custom_mb_input: String,
    running: bool,
    progress: f32,
    shared_progress: Arc<Mutex<f32>>,
    last_output: Option<PathBuf>,
    last_output_size_mb: Option<f64>,
    status: String,
    status_is_error: bool,
}

impl ClipCut {
    fn new() -> (Self, Task<Message>) {
        let ffmpeg_ok = check_ffmpeg_available();
        let encoders = if ffmpeg_ok {
            detect_encoders()
        } else {
            vec![VideoEncoder::X264]
        };
        let selected_encoder = encoders[0];
        let status = if ffmpeg_ok {
            format!(
                "Listo · Arrastra un video o selecciona un archivo ({})",
                selected_encoder.short_badge()
            )
        } else {
            "FFmpeg no detectado en PATH. Instálalo con: winget install Gyan.FFmpeg".to_string()
        };

        (
            Self {
                ffmpeg_ok,
                encoders,
                selected_encoder,
                mode: ExportMode::Discord10Mb,
                mute_audio: false,
                cap_30fps: false,
                media: None,
                is_drag_hovered: false,
                start_secs: 0.0,
                end_secs: 0.0,
                start_input: "00:00:00".to_string(),
                end_input: "00:00:00".to_string(),
                custom_mb_input: "15".to_string(),
                running: false,
                progress: 0.0,
                shared_progress: Arc::new(Mutex::new(0.0)),
                last_output: None,
                last_output_size_mb: None,
                status,
                status_is_error: !ffmpeg_ok,
            },
            Task::none(),
        )
    }

    fn load_file(&mut self, path: PathBuf) {
        self.is_drag_hovered = false;
        if !self.ffmpeg_ok {
            self.set_error("Instala FFmpeg primero: winget install Gyan.FFmpeg");
            return;
        }
        match probe_media(&path) {
            Ok(info) => {
                let dur = info.duration_secs.max(0.0);
                self.start_secs = 0.0;
                self.end_secs = dur;
                self.start_input = "00:00:00".to_string();
                self.end_input = format_timecode(dur);
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("video");
                self.set_status(format!(
                    "Video cargado: {} ({})",
                    name,
                    format_timecode(dur)
                ));
                self.last_output = None;
                self.last_output_size_mb = None;
                self.progress = 0.0;
                self.media = Some(info);
            }
            Err(e) => {
                self.set_error(format!("Error analizando video: {}", e));
            }
        }
    }

    fn set_status(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_is_error = false;
    }

    fn set_error(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_is_error = true;
    }

    fn sync_time_inputs(&mut self) {
        self.start_input = format_timecode(self.start_secs);
        self.end_input = format_timecode(self.end_secs);
    }

    fn duration_secs(&self) -> f64 {
        self.media.as_ref().map(|m| m.duration_secs).unwrap_or(0.0)
    }

    fn clip_duration(&self) -> f64 {
        (self.end_secs - self.start_secs).max(0.0)
    }

    fn target_mb(&self) -> Option<f64> {
        match self.mode {
            ExportMode::Discord10Mb => Some(9.5),
            ExportMode::WhatsApp25Mb => Some(24.0),
            ExportMode::CustomMb => self.custom_mb_input.trim().replace(',', ".").parse::<f64>().ok(),
            _ => None,
        }
    }

    fn export_options(&self) -> ExportOptions {
        ExportOptions {
            mute_audio: self.mute_audio,
            cap_30fps: self.cap_30fps,
        }
    }
}

fn subscription(state: &ClipCut) -> Subscription<Message> {
    let events = event::listen().map(Message::EventOccurred);
    if state.running {
        Subscription::batch([
            events,
            iced::time::every(Duration::from_millis(180)).map(|_| Message::ProgressTick),
        ])
    } else {
        events
    }
}

fn update(state: &mut ClipCut, message: Message) -> Task<Message> {
    match message {
        Message::RecheckFfmpeg => {
            state.ffmpeg_ok = check_ffmpeg_available();
            if state.ffmpeg_ok {
                state.encoders = detect_encoders();
                state.selected_encoder = state.encoders[0];
                state.set_status(format!(
                    "FFmpeg listo · Encoder activo: {}",
                    state.selected_encoder.short_badge()
                ));
            } else {
                state.set_error("Aún no se encuentra ffmpeg/ffprobe en PATH.");
            }
        }
        Message::PickFile => {
            return Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .add_filter("Video", &["mp4", "mkv", "mov", "avi", "webm", "flv"])
                        .pick_file()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                Message::FileSelected,
            );
        }
        Message::FileSelected(Some(path)) => state.load_file(path),
        Message::FileSelected(None) => {}
        Message::EventOccurred(Event::Window(window::Event::FileHovered(_))) => {
            state.is_drag_hovered = true;
        }
        Message::EventOccurred(Event::Window(window::Event::FilesHoveredLeft)) => {
            state.is_drag_hovered = false;
        }
        Message::EventOccurred(Event::Window(window::Event::FileDropped(path))) => {
            state.is_drag_hovered = false;
            state.load_file(path);
        }
        Message::EventOccurred(_) => {}
        Message::TimelineChanged(ev) => {
            let dur = state.duration_secs();
            if dur <= 0.1 {
                return Task::none();
            }
            match ev {
                TimelineEvent::StartChanged(s) => {
                    state.start_secs = s.clamp(0.0, (state.end_secs - 0.2).max(0.0));
                }
                TimelineEvent::EndChanged(e) => {
                    state.end_secs = e.clamp((state.start_secs + 0.2).min(dur), dur);
                }
                TimelineEvent::RangeMoved(s, e) => {
                    state.start_secs = s.clamp(0.0, dur);
                    state.end_secs = e.clamp(state.start_secs, dur);
                }
            }
            state.sync_time_inputs();
        }
        Message::StartSliderChanged(v) => {
            let dur = state.duration_secs();
            if dur > 0.2 {
                state.start_secs = v.clamp(0.0, (state.end_secs - 0.2).max(0.0));
                state.start_input = format_timecode(state.start_secs);
            }
        }
        Message::EndSliderChanged(v) => {
            let dur = state.duration_secs();
            if dur > 0.2 {
                state.end_secs = v.clamp((state.start_secs + 0.2).min(dur), dur);
                state.end_input = format_timecode(state.end_secs);
            }
        }
        Message::StartChanged(v) => {
            state.start_input = v.clone();
            if let Ok(parsed) = parse_timecode(&v) {
                let dur = state.duration_secs();
                if dur > 0.0 {
                    state.start_secs = parsed.clamp(0.0, dur);
                } else {
                    state.start_secs = parsed.max(0.0);
                }
            }
        }
        Message::EndChanged(v) => {
            state.end_input = v.clone();
            if let Ok(parsed) = parse_timecode(&v) {
                let dur = state.duration_secs();
                if dur > 0.0 {
                    state.end_secs = parsed.clamp(0.0, dur);
                } else {
                    state.end_secs = parsed.max(0.0);
                }
            }
        }
        Message::NudgeStart(delta) => {
            let dur = state.duration_secs();
            if dur > 0.2 {
                let max_s = (state.end_secs - 0.2).max(0.0);
                state.start_secs = (state.start_secs + delta).clamp(0.0, max_s);
                state.start_input = format_timecode(state.start_secs);
            }
        }
        Message::NudgeEnd(delta) => {
            let dur = state.duration_secs();
            if dur > 0.2 {
                let min_e = (state.start_secs + 0.2).min(dur);
                state.end_secs = (state.end_secs + delta).clamp(min_e, dur);
                state.end_input = format_timecode(state.end_secs);
            }
        }
        Message::ApplyQuickTrim(preset) => {
            let dur = state.duration_secs();
            if dur <= 0.2 {
                return Task::none();
            }
            match preset {
                QuickTrim::Full => {
                    state.start_secs = 0.0;
                    state.end_secs = dur;
                }
                QuickTrim::First30 => {
                    state.start_secs = 0.0;
                    state.end_secs = dur.min(30.0);
                }
                QuickTrim::Last30 => {
                    state.end_secs = dur;
                    state.start_secs = (dur - 30.0).max(0.0);
                }
                QuickTrim::MiddleHalf => {
                    let span = dur * 0.5;
                    state.start_secs = (dur - span) * 0.5;
                    state.end_secs = state.start_secs + span;
                }
            }
            state.sync_time_inputs();
        }
        Message::CustomMbChanged(v) => state.custom_mb_input = v,
        Message::ModeSelected(m) => state.mode = m,
        Message::EncoderSelected(e) => state.selected_encoder = e,
        Message::MuteAudioToggled(v) => state.mute_audio = v,
        Message::Cap30FpsToggled(v) => state.cap_30fps = v,
        Message::RunExport => {
            let Some(media) = state.media.clone() else {
                state.set_error("Primero selecciona o arrastra un archivo de video.");
                return Task::none();
            };
            let start = match parse_timecode(&state.start_input) {
                Ok(v) => v,
                Err(e) => {
                    state.set_error(e);
                    return Task::none();
                }
            };
            let end = match parse_timecode(&state.end_input) {
                Ok(v) => v,
                Err(e) => {
                    state.set_error(e);
                    return Task::none();
                }
            };
            if end <= start {
                state.set_error("El tiempo final debe ser mayor al tiempo inicial.");
                return Task::none();
            }
            state.start_secs = start;
            state.end_secs = end;
            let clip_duration = end - start;
            let options = state.export_options();

            let plan = if let Some(mb) = state.target_mb() {
                match calculate_bitrate_plan(clip_duration, mb, media.height, options.mute_audio) {
                    Ok(p) => Some(p),
                    Err(e) => {
                        state.set_error(e);
                        return Task::none();
                    }
                }
            } else if matches!(state.mode, ExportMode::CustomMb) {
                state.set_error("Ingresa un tamaño objetivo válido en MB (ej. 15).");
                return Task::none();
            } else {
                None
            };

            let out_path = suggested_output_path(Path::new(&media.path), state.mode);
            let out_str = out_path.to_string_lossy().to_string();
            let args = build_ffmpeg_args(
                &media.path,
                &out_str,
                start,
                end,
                state.mode,
                state.selected_encoder,
                plan.as_ref(),
                options,
            );

            state.running = true;
            state.progress = 0.0;
            state.last_output = None;
            state.last_output_size_mb = None;
            if let Ok(mut p) = state.shared_progress.lock() {
                *p = 0.0;
            }
            let shared_progress = state.shared_progress.clone();
            state.set_status(format!(
                "Exportando {} con {}...",
                out_path.file_name().unwrap_or_default().to_string_lossy(),
                if state.mode == ExportMode::LosslessTrim {
                    "copia directa".to_string()
                } else {
                    state.selected_encoder.short_badge().to_string()
                }
            ));

            return Task::perform(
                async move { run_ffmpeg_job(args, clip_duration, out_path, shared_progress).await },
                Message::ExportFinished,
            );
        }
        Message::ProgressTick => {
            if let Ok(p) = state.shared_progress.lock() {
                state.progress = *p;
            }
        }
        Message::ExportFinished(res) => {
            state.running = false;
            match res {
                Ok(path) => {
                    let size_mb = std::fs::metadata(&path)
                        .map(|m| m.len() as f64 / (1024.0 * 1024.0))
                        .unwrap_or(0.0);
                    state.progress = 1.0;
                    state.last_output_size_mb = Some(size_mb);
                    state.set_status(format!(
                        "Exportado: {} · {:.2} MB",
                        path.file_name().unwrap_or_default().to_string_lossy(),
                        size_mb
                    ));
                    state.last_output = Some(path);
                }
                Err(e) => {
                    state.progress = 0.0;
                    state.set_error(format!("Error exportando: {}", e));
                }
            }
        }
        Message::OpenVideo => {
            if let Some(out) = &state.last_output {
                let mut cmd = Command::new("cmd");
                cmd.args(["/c", "start", ""]).arg(out);
                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);
                let _ = cmd.spawn();
            }
        }
        Message::OpenOutputFolder => {
            if let Some(out) = &state.last_output {
                let _ = Command::new("explorer")
                    .arg(format!("/select,{}", out.display()))
                    .spawn();
            }
        }
    }
    Task::none()
}

async fn run_ffmpeg_job(
    args: Vec<String>,
    clip_duration: f64,
    out_path: PathBuf,
    shared_progress: Arc<Mutex<f32>>,
) -> Result<PathBuf, String> {
    let mut cmd = tokio::process::Command::new("ffmpeg");
    cmd.args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("No se pudo lanzar ffmpeg: {}", e))?;

    if let Some(stdout) = child.stdout.take() {
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(p) = parse_progress_line(&line, clip_duration) {
                if let Ok(mut guard) = shared_progress.lock() {
                    *guard = p;
                }
            }
        }
    }

    let output = child
        .wait_with_output()
        .await
        .map_err(|e| format!("Error esperando a ffmpeg: {}", e))?;

    if output.status.success() {
        Ok(out_path)
    } else {
        let err = String::from_utf8_lossy(&output.stderr);
        let msg = if err.trim().is_empty() {
            "FFmpeg terminó con un error desconocido.".to_string()
        } else {
            err.trim().to_string()
        };
        Err(msg)
    }
}

fn preset_accent(mode: ExportMode) -> Color {
    match mode {
        ExportMode::LosslessTrim => theme::CYAN,
        ExportMode::Discord10Mb => theme::DISCORD,
        ExportMode::WhatsApp25Mb => theme::WHATSAPP,
        ExportMode::CustomMb => theme::AMBER,
        ExportMode::AudioMp3 => theme::ROSE,
        ExportMode::AudioOpus => theme::MAGENTA,
        ExportMode::Gif => theme::VIOLET,
    }
}

fn preset_short_tag(mode: ExportMode) -> &'static str {
    match mode {
        ExportMode::LosslessTrim => "COPY",
        ExportMode::Discord10Mb => "9.5 MB",
        ExportMode::WhatsApp25Mb => "24 MB",
        ExportMode::CustomMb => "MB",
        ExportMode::AudioMp3 => "MP3",
        ExportMode::AudioOpus => "OPUS",
        ExportMode::Gif => "GIF",
    }
}

fn badge<'a>(label: impl Into<String>, accent: Color) -> Element<'a, Message> {
    container(text(label.into()).size(10))
        .padding([3, 9])
        .style(theme::badge_style(accent))
        .into()
}

fn preset_button(state: &ClipCut, mode: ExportMode) -> Element<'_, Message> {
    let accent = preset_accent(mode);
    let selected = state.mode == mode;
    let title_color = if selected {
        Color::WHITE
    } else {
        theme::TEXT_PRIMARY
    };
    let sub_color = if selected {
        theme::TEXT_SECONDARY
    } else {
        theme::TEXT_MUTED
    };

    let mut card_col = column![
        row![
            text(mode.label()).size(12).color(title_color),
            Space::with_width(Length::Fill),
            badge(preset_short_tag(mode), accent),
        ]
        .align_y(Alignment::Center)
        .spacing(6),
        text(mode.subtitle()).size(10).color(sub_color),
    ]
    .spacing(4);

    if mode == ExportMode::CustomMb && selected {
        card_col = card_col.push(
            row![
                text("Límite:").size(10).color(theme::AMBER),
                text_input("15", &state.custom_mb_input)
                    .on_input(Message::CustomMbChanged)
                    .style(theme::text_input_style)
                    .padding([3, 8])
                    .size(11)
                    .width(Length::Fixed(64.0)),
                text("MB").size(10).color(theme::TEXT_MUTED),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
    }

    button(card_col)
        .width(Length::Fill)
        .padding([9, 11])
        .style(theme::preset_card_button(accent, selected))
        .on_press(Message::ModeSelected(mode))
        .into()
}

fn view_header(state: &ClipCut) -> Element<'_, Message> {
    let logo = container(text("CC").size(16).color(Color::WHITE))
        .width(Length::Fixed(40.0))
        .height(Length::Fixed(40.0))
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(theme::brand_icon_style);

    let enc_badge = if state.selected_encoder.is_hardware() {
        badge(
            format!("{} ACTIVO", state.selected_encoder.short_badge()),
            theme::EMERALD,
        )
    } else {
        badge(state.selected_encoder.short_badge(), theme::TEXT_MUTED)
    };

    row![
        logo,
        column![
            row![
                text("ClipCut").size(22).color(theme::TEXT_PRIMARY),
                badge("STUDIO v0.2", theme::VIOLET_LIGHT),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text("Recorte sin pérdida y compresión inteligente")
                .size(11)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(1),
        Space::with_width(Length::Fill),
        enc_badge,
        button(text("Seleccionar video").size(12))
            .style(theme::secondary_button)
            .padding([8, 15])
            .on_press(Message::PickFile),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

fn view_dropzone(state: &ClipCut) -> Element<'_, Message> {
    let inner: Element<'_, Message> = if state.is_drag_hovered {
        column![
            text("Suelta tu video aquí").size(17).color(theme::CYAN),
            text("Se cargará al instante en la línea de tiempo")
                .size(11)
                .color(theme::TEXT_SECONDARY),
        ]
        .align_x(Alignment::Center)
        .spacing(4)
        .padding([18, 20])
        .into()
    } else if let Some(m) = &state.media {
        let size_mb = m.size_bytes as f64 / (1024.0 * 1024.0);
        let file_name = Path::new(&m.path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&m.path);
        let audio_lbl = if m.audio_codec.is_empty() {
            "Sin audio".to_string()
        } else {
            m.audio_codec.to_uppercase()
        };

        row![
            column![
                row![
                    text(file_name).size(14).color(theme::TEXT_PRIMARY),
                    badge(format!("{:.1} MB", size_mb), theme::CYAN),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                row![
                    badge(format_timecode(m.duration_secs), theme::VIOLET_LIGHT),
                    badge(format!("{}×{}", m.width, m.height), theme::TEXT_SECONDARY),
                    badge(m.video_codec.to_uppercase(), theme::MAGENTA),
                    badge(audio_lbl, theme::TEXT_MUTED),
                    badge(format!("{} kbps", m.bitrate_kbps), theme::AMBER),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            ]
            .spacing(7)
            .width(Length::Fill),
            button(text("Cambiar").size(11))
                .style(theme::secondary_button)
                .padding([6, 12])
                .on_press(Message::PickFile),
        ]
        .spacing(12)
        .padding([12, 16])
        .align_y(Alignment::Center)
        .into()
    } else {
        column![
            text("Arrastra un video aquí o haz clic en Seleccionar video")
                .size(14)
                .color(theme::TEXT_PRIMARY),
            text("MP4 · MKV · MOV · AVI · WebM · FLV — Detección automática de resolución y codec")
                .size(11)
                .color(theme::TEXT_MUTED),
        ]
        .align_x(Alignment::Center)
        .spacing(4)
        .padding([18, 20])
        .into()
    };

    container(inner)
        .width(Length::Fill)
        .center_x(Length::Fill)
        .style(theme::dropzone_style(
            state.is_drag_hovered,
            state.media.is_some(),
        ))
        .into()
}

fn view_timeline_card(state: &ClipCut) -> Element<'_, Message> {
    let has_media = state.media.is_some() && state.duration_secs() > 0.2;
    let dur = state.duration_secs().max(0.2);

    let full_active = has_media && state.start_secs < 0.3 && (dur - state.end_secs).abs() < 0.3;
    let first30_active = has_media && state.start_secs < 0.3 && (state.end_secs - dur.min(30.0)).abs() < 0.3;
    let last30_active = has_media && (state.end_secs - dur).abs() < 0.3 && (state.start_secs - (dur - 30.0).max(0.0)).abs() < 0.3;

    let mut chips = row![
        text("LÍNEA DE TIEMPO").size(10).color(theme::TEXT_SECONDARY),
        Space::with_width(Length::Fill),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    for (label, preset, active) in [
        ("Todo", QuickTrim::Full, full_active),
        ("Primeros 30s", QuickTrim::First30, first30_active),
        ("Últimos 30s", QuickTrim::Last30, last30_active),
        ("Mitad", QuickTrim::MiddleHalf, false),
    ] {
        let mut b = button(text(label).size(10))
            .padding([4, 9])
            .style(theme::chip_button(active));
        if has_media {
            b = b.on_press(Message::ApplyQuickTrim(preset));
        }
        chips = chips.push(b);
    }

    let canvas_widget =
        Timeline::new(state.duration_secs(), state.start_secs, state.end_secs, Message::TimelineChanged)
            .view();

    let start_nudge_minus = {
        let mut b = button(text("-1s").size(10))
            .padding([5, 7])
            .style(theme::chip_button(false));
        if has_media {
            b = b.on_press(Message::NudgeStart(-1.0));
        }
        b
    };
    let start_nudge_plus = {
        let mut b = button(text("+1s").size(10))
            .padding([5, 7])
            .style(theme::chip_button(false));
        if has_media {
            b = b.on_press(Message::NudgeStart(1.0));
        }
        b
    };
    let end_nudge_minus = {
        let mut b = button(text("-1s").size(10))
            .padding([5, 7])
            .style(theme::chip_button(false));
        if has_media {
            b = b.on_press(Message::NudgeEnd(-1.0));
        }
        b
    };
    let end_nudge_plus = {
        let mut b = button(text("+1s").size(10))
            .padding([5, 7])
            .style(theme::chip_button(false));
        if has_media {
            b = b.on_press(Message::NudgeEnd(1.0));
        }
        b
    };

    let controls_row = row![
        column![
            row![
                text("Inicio").size(11).color(theme::MAGENTA),
                Space::with_width(Length::Fill),
                start_nudge_minus,
                text_input("00:00:00", &state.start_input)
                    .on_input(Message::StartChanged)
                    .style(theme::text_input_style)
                    .padding([4, 8])
                    .size(11)
                    .width(Length::Fixed(82.0)),
                start_nudge_plus,
            ]
            .spacing(5)
            .align_y(Alignment::Center),
            slider(
                0.0..=dur,
                state.start_secs.clamp(0.0, dur),
                Message::StartSliderChanged
            )
            .step(0.1)
            .style(theme::slider_style(theme::MAGENTA)),
        ]
        .spacing(5)
        .width(Length::Fill),
        container(
            column![
                text("DURACIÓN").size(9).color(theme::TEXT_DIM),
                text(format_timecode_short(state.clip_duration()))
                    .size(14)
                    .color(theme::CYAN),
            ]
            .align_x(Alignment::Center)
            .spacing(1),
        )
        .padding([6, 12])
        .style(theme::inner_box_style),
        column![
            row![
                text("Fin").size(11).color(theme::CYAN),
                Space::with_width(Length::Fill),
                end_nudge_minus,
                text_input("00:00:30", &state.end_input)
                    .on_input(Message::EndChanged)
                    .style(theme::text_input_style)
                    .padding([4, 8])
                    .size(11)
                    .width(Length::Fixed(82.0)),
                end_nudge_plus,
            ]
            .spacing(5)
            .align_y(Alignment::Center),
            slider(
                0.0..=dur,
                state.end_secs.clamp(0.0, dur),
                Message::EndSliderChanged
            )
            .step(0.1)
            .style(theme::slider_style(theme::CYAN)),
        ]
        .spacing(5)
        .width(Length::Fill),
    ]
    .spacing(14)
    .align_y(Alignment::Center);

    container(
        column![chips, canvas_widget, controls_row]
            .spacing(6)
            .padding([12, 16]),
    )
    .width(Length::Fill)
    .style(theme::card_style)
    .into()
}

fn view_presets_card(state: &ClipCut) -> Element<'_, Message> {
    let row_video = row![
        preset_button(state, ExportMode::LosslessTrim),
        preset_button(state, ExportMode::Discord10Mb),
        preset_button(state, ExportMode::WhatsApp25Mb),
        preset_button(state, ExportMode::CustomMb),
    ]
    .spacing(9);

    let row_other = row![
        preset_button(state, ExportMode::AudioMp3),
        preset_button(state, ExportMode::AudioOpus),
        preset_button(state, ExportMode::Gif),
    ]
    .spacing(9);

    container(
        column![
            text("MODO DE EXPORTACIÓN")
                .size(10)
                .color(theme::TEXT_SECONDARY),
            row_video,
            row_other,
        ]
        .spacing(8)
        .padding([12, 16]),
    )
    .width(Length::Fill)
    .style(theme::card_style)
    .into()
}

fn view_budget_card(state: &ClipCut) -> Element<'_, Message> {
    let is_compressed = state.mode.is_compressed();
    let enc_badge = if state.selected_encoder.is_hardware() {
        badge("GPU ACTIVO", theme::EMERALD)
    } else {
        badge("CPU", theme::TEXT_MUTED)
    };

    let encoder_section = column![
        row![
            text("CODIFICADOR DE VIDEO")
                .size(10)
                .color(theme::TEXT_SECONDARY),
            Space::with_width(Length::Fill),
            enc_badge,
        ]
        .align_y(Alignment::Center),
        pick_list(
            state.encoders.as_slice(),
            Some(state.selected_encoder),
            Message::EncoderSelected
        )
        .width(Length::Fill)
        .padding([7, 10])
        .text_size(12)
        .style(theme::pick_list_style)
        .menu_style(theme::pick_list_menu_style),
        row![
            checkbox("Quitar audio (+calidad video)", state.mute_audio)
                .on_toggle(Message::MuteAudioToggled)
                .size(16)
                .text_size(11)
                .style(theme::checkbox_style),
            Space::with_width(Length::Fixed(10.0)),
            checkbox("Limitar a 30 FPS", state.cap_30fps)
                .on_toggle(Message::Cap30FpsToggled)
                .size(16)
                .text_size(11)
                .style(theme::checkbox_style),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    ]
    .spacing(8)
    .width(Length::FillPortion(10));

    let budget_section: Element<'_, Message> = if is_compressed {
        let orig_mb = state
            .media
            .as_ref()
            .map(|m| m.size_bytes as f64 / (1024.0 * 1024.0));
        let target_mb = state.target_mb();
        let clip_dur = state.clip_duration();
        let source_h = state.media.as_ref().map(|m| m.height).unwrap_or(0);

        let plan_opt = target_mb
            .and_then(|mb| calculate_bitrate_plan(clip_dur, mb, source_h, state.mute_audio).ok());

        let header_row = match (orig_mb, target_mb) {
            (Some(orig), Some(tgt)) => row![
                text(format!("Original {:.1} MB", orig))
                    .size(12)
                    .color(theme::TEXT_MUTED),
                text("→").size(12).color(theme::VIOLET_LIGHT),
                text(format!("Objetivo {:.1} MB", tgt))
                    .size(13)
                    .color(theme::CYAN),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
            (None, Some(tgt)) => row![
                text("Objetivo:").size(12).color(theme::TEXT_MUTED),
                text(format!("{:.1} MB", tgt)).size(13).color(theme::CYAN),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            _ => row![text("Ingresa un límite válido en MB")
                .size(12)
                .color(theme::AMBER)],
        };

        let content_col = if let Some(plan) = plan_opt {
            let total = (plan.video_kbps + plan.audio_kbps).max(1);
            let video_parts = ((plan.video_kbps as f32 / total as f32) * 100.0)
                .round()
                .clamp(1.0, 100.0) as u16;
            let audio_parts = 100u16.saturating_sub(video_parts);

            let mut split_bar = row![container(Space::with_height(Length::Fixed(10.0)))
                .width(Length::FillPortion(video_parts))
                .style(theme::bitrate_video_gradient_style(audio_parts == 0))];
            if audio_parts > 0 {
                split_bar = split_bar.push(
                    container(Space::with_height(Length::Fixed(10.0)))
                        .width(Length::FillPortion(audio_parts))
                        .style(theme::bitrate_segment_style(theme::MAGENTA, 0.0, 5.0)),
                );
            }

            let res_badge = if let Some(h) = plan.scale_height {
                badge(format!("Reescalado automático {}p", h), theme::AMBER)
            } else {
                badge("Resolución original", theme::EMERALD)
            };

            let audio_text = if plan.muted || plan.audio_kbps == 0 {
                "Audio: Silenciado (100% video)".to_string()
            } else {
                format!("Audio: {} kbps", plan.audio_kbps)
            };

            let fps_badge = if state.cap_30fps {
                badge("30 FPS cap", theme::VIOLET_LIGHT)
            } else {
                badge("FPS original", theme::TEXT_MUTED)
            };

            column![
                row![header_row, Space::with_width(Length::Fill), res_badge]
                    .align_y(Alignment::Center),
                split_bar,
                row![
                    text(format!("Video: {} kbps", plan.video_kbps))
                        .size(11)
                        .color(theme::CYAN),
                    Space::with_width(Length::Fixed(8.0)),
                    text(audio_text)
                        .size(11)
                        .color(if plan.muted {
                            theme::EMERALD
                        } else {
                            theme::MAGENTA
                        }),
                    Space::with_width(Length::Fill),
                    fps_badge,
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(8)
        } else {
            column![
                header_row,
                text("Carga un video y define un recorte válido para calcular el reparto de video/audio kbps.")
                    .size(11)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(6)
        };

        container(content_col)
            .padding([10, 12])
            .width(Length::FillPortion(13))
            .style(theme::inner_box_style)
            .into()
    } else {
        let (title, detail, accent) = match state.mode {
            ExportMode::LosslessTrim => (
                "Recorte instantáneo sin recodificar",
                if state.mute_audio {
                    "Copia de stream directa (-c copy) sin pista de audio (-an). Calidad 100% idéntica al original."
                } else {
                    "Copia de stream directa (-c copy). Calidad 100% original en segundos, usando -t exacto."
                },
                theme::CYAN,
            ),
            ExportMode::AudioMp3 => (
                "Extracción de audio MP3",
                "Exporta solo la pista de audio en MP3 (libmp3lame · 192 kbps) del tramo seleccionado.",
                theme::ROSE,
            ),
            ExportMode::AudioOpus => (
                "Extracción de audio Opus",
                "Exporta solo la pista de audio en Opus (libopus · 96 kbps), ideal para Discord y voz.",
                theme::MAGENTA,
            ),
            ExportMode::Gif => (
                "Conversión a GIF HD optimizado",
                "Genera paleta adaptativa Lanczos a 15 FPS y 640 px de ancho para máxima nitidez.",
                theme::VIOLET_LIGHT,
            ),
            _ => ("", "", theme::VIOLET_LIGHT),
        };

        container(
            column![
                row![
                    badge(state.mode.label(), accent),
                    text(title).size(12).color(theme::TEXT_PRIMARY),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                text(detail).size(11).color(theme::TEXT_MUTED),
            ]
            .spacing(7),
        )
        .padding([11, 13])
        .width(Length::FillPortion(13))
        .style(theme::inner_box_style)
        .into()
    };

    container(
        row![budget_section, encoder_section]
            .spacing(14)
            .align_y(Alignment::Center)
            .padding([12, 16]),
    )
    .width(Length::Fill)
    .style(theme::card_style)
    .into()
}

fn view_action_dock(state: &ClipCut) -> Element<'_, Message> {
    let pct = (state.progress.clamp(0.0, 1.0)) * 100.0;
    let pct_label = if state.running {
        format!("{:.1}%", pct)
    } else if state.last_output.is_some() && pct >= 99.9 {
        "100%".to_string()
    } else {
        "0%".to_string()
    };

    let cta_label = if state.running {
        format!("EXPORTANDO... {:.0}%", pct)
    } else {
        "EXPORTAR CLIP".to_string()
    };

    let can_export = !state.running && state.ffmpeg_ok && state.media.is_some();
    let mut export_btn = button(
        text(cta_label)
            .size(13)
            .color(if can_export {
                Color::WHITE
            } else {
                theme::TEXT_MUTED
            }),
    )
    .style(theme::primary_cta_button)
    .padding([12, 26]);
    if can_export {
        export_btn = export_btn.on_press(Message::RunExport);
    }

    let status_color = if state.status_is_error {
        theme::ROSE
    } else if state.last_output.is_some() && !state.running {
        theme::EMERALD
    } else {
        theme::TEXT_SECONDARY
    };

    let mut progress_col = column![
        row![
            text(&state.status).size(11).color(status_color),
            Space::with_width(Length::Fill),
            text(pct_label).size(11).color(theme::CYAN),
        ]
        .align_y(Alignment::Center),
        progress_bar(0.0..=1.0, state.progress.clamp(0.0, 1.0))
            .height(9)
            .style(theme::progress_bar_style),
    ]
    .spacing(5)
    .width(Length::Fill);

    if let Some(size_mb) = state.last_output_size_mb {
        if !state.running {
            progress_col = progress_col.push(
                text(format!("Archivo listo en disco · {:.2} MB", size_mb))
                    .size(10)
                    .color(theme::TEXT_MUTED),
            );
        }
    }

    let mut dock_row = row![export_btn, progress_col]
        .spacing(16)
        .align_y(Alignment::Center);

    if state.last_output.is_some() && !state.running {
        dock_row = dock_row.push(
            button(text("Abrir video").size(12))
                .style(theme::accent_action_button(theme::EMERALD))
                .padding([10, 14])
                .on_press(Message::OpenVideo),
        );
        dock_row = dock_row.push(
            button(text("Mostrar en carpeta").size(12))
                .style(theme::secondary_button)
                .padding([10, 14])
                .on_press(Message::OpenOutputFolder),
        );
    }

    container(dock_row)
        .padding([13, 16])
        .width(Length::Fill)
        .style(theme::dock_style)
        .into()
}

fn view(state: &ClipCut) -> Element<'_, Message> {
    let mut content = column![view_header(state)].spacing(11).padding([16, 20]);

    if !state.ffmpeg_ok {
        content = content.push(
            container(
                row![
                    column![
                        text("FFmpeg no está instalado o no está en PATH")
                            .size(13)
                            .color(theme::AMBER),
                        text("Instálalo desde PowerShell: winget install Gyan.FFmpeg")
                            .size(11)
                            .color(theme::TEXT_PRIMARY),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    button(text("Volver a comprobar").size(11))
                        .style(theme::secondary_button)
                        .padding([7, 13])
                        .on_press(Message::RecheckFfmpeg),
                ]
                .align_y(Alignment::Center)
                .padding([10, 14]),
            )
            .width(Length::Fill)
            .style(theme::warning_card_style),
        );
    }

    content = content
        .push(view_dropzone(state))
        .push(view_timeline_card(state))
        .push(view_presets_card(state))
        .push(view_budget_card(state))
        .push(view_action_dock(state));

    let body = scrollable(content)
        .style(theme::scrollable_style)
        .width(Length::Fill)
        .height(Length::Fill);

    container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_background)
        .into()
}
