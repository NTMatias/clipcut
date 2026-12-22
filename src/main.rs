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
    button, checkbox, column, container, image, pick_list, progress_bar, row, scrollable, slider,
    text, text_input, Space,
};
use iced::{
    event, window, Alignment, Color, ContentFit, Element, Event, Font, Length, Size, Subscription,
    Task,
};
use tokio::io::{AsyncBufReadExt, BufReader};

use bitrate::{calculate_bitrate_plan, format_timecode, format_timecode_short, parse_timecode};
use encoder::{
    build_ffmpeg_args, detect_encoders, parse_progress_line, suggested_output_path, AspectCrop,
    ExportMode, ExportOptions, SpeedPreset, VideoEncoder, VolumeLevel,
};
use probe::{check_ffmpeg_available, extract_preview_frame, probe_media, MediaInfo};
use timeline::{Timeline, TimelineEvent};

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use encoder::CREATE_NO_WINDOW;

fn main() -> iced::Result {
    std::env::set_var("WGPU_POWER_PREFERENCE", "low");

    iced::application(
        "ClipCut v0.3 — Estudio Minimalista de Recorte y Compresión",
        update,
        view,
    )
    .theme(|_| theme::studio_theme())
    .default_font(Font::with_name("Fira Sans"))
    .subscription(subscription)
    .window(window::Settings {
        size: Size::new(1160.0, 740.0),
        min_size: Some(Size::new(960.0, 640.0)),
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

#[derive(Debug, Clone, Copy)]
enum PreviewTarget {
    Start,
    Middle,
    End,
    Refresh,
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
    RequestPreview(PreviewTarget),
    PreviewLoaded(u64, f64, Result<Vec<u8>, String>),
    CustomMbChanged(String),
    ModeSelected(ExportMode),
    CropSelected(AspectCrop),
    SpeedSelected(SpeedPreset),
    VolumeSelected(VolumeLevel),
    EncoderSelected(VideoEncoder),
    MuteAudioToggled(bool),
    Cap30FpsToggled(bool),
    RunExport,
    ExportFinished(Result<PathBuf, String>),
    ProgressTick,
    ClearFlash(u64),
    OpenVideo,
    OpenOutputFolder,
    RecheckFfmpeg,
}

struct ClipCut {
    ffmpeg_ok: bool,
    encoders: Vec<VideoEncoder>,
    selected_encoder: VideoEncoder,
    mode: ExportMode,
    crop: AspectCrop,
    speed: SpeedPreset,
    volume: VolumeLevel,
    mute_audio: bool,
    cap_30fps: bool,
    media: Option<MediaInfo>,
    is_drag_hovered: bool,
    start_secs: f64,
    end_secs: f64,
    start_input: String,
    end_input: String,
    custom_mb_input: String,
    preview_handle: Option<image::Handle>,
    preview_time_secs: Option<f64>,
    preview_loading: bool,
    preview_error: Option<String>,
    preview_seq: u64,
    running: bool,
    progress: f32,
    shared_progress: Arc<Mutex<f32>>,
    last_output: Option<PathBuf>,
    last_output_size_mb: Option<f64>,
    status: String,
    status_is_error: bool,
    flash_msg: Option<String>,
    flash_seq: u64,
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
                "Listo · Arrastra o abre un video ({})",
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
                crop: AspectCrop::Original,
                speed: SpeedPreset::Normal1x,
                volume: VolumeLevel::V100,
                mute_audio: false,
                cap_30fps: false,
                media: None,
                is_drag_hovered: false,
                start_secs: 0.0,
                end_secs: 0.0,
                start_input: "00:00:00".to_string(),
                end_input: "00:00:00".to_string(),
                custom_mb_input: "15".to_string(),
                preview_handle: None,
                preview_time_secs: None,
                preview_loading: false,
                preview_error: None,
                preview_seq: 0,
                running: false,
                progress: 0.0,
                shared_progress: Arc::new(Mutex::new(0.0)),
                last_output: None,
                last_output_size_mb: None,
                status,
                status_is_error: !ffmpeg_ok,
                flash_msg: None,
                flash_seq: 0,
            },
            Task::none(),
        )
    }

    fn trigger_flash(&mut self, msg: impl Into<String>) -> Task<Message> {
        self.flash_seq = self.flash_seq.wrapping_add(1);
        let seq = self.flash_seq;
        self.flash_msg = Some(msg.into());
        Task::perform(
            async move {
                tokio::time::sleep(Duration::from_millis(2400)).await;
                seq
            },
            Message::ClearFlash,
        )
    }

    fn load_file(&mut self, path: PathBuf) -> Task<Message> {
        self.is_drag_hovered = false;
        if !self.ffmpeg_ok {
            self.set_error("Instala FFmpeg primero: winget install Gyan.FFmpeg");
            return Task::none();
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
                self.preview_handle = None;
                self.preview_error = None;
                self.preview_time_secs = Some(0.0);
                self.media = Some(info);
                self.request_preview_at(0.0)
            }
            Err(e) => {
                self.set_error(format!("Error analizando video: {}", e));
                Task::none()
            }
        }
    }

    fn request_preview_at(&mut self, secs: f64) -> Task<Message> {
        let Some(media) = &self.media else {
            return Task::none();
        };
        let max_t = (media.duration_secs - 0.05).max(0.0);
        let target = secs.clamp(0.0, max_t);
        let path = media.path.clone();
        self.preview_seq = self.preview_seq.wrapping_add(1);
        let seq = self.preview_seq;
        self.preview_loading = true;
        self.preview_error = None;
        self.preview_time_secs = Some(target);
        Task::perform(
            async move {
                let res = extract_preview_frame(path, target).await;
                (seq, target, res)
            },
            |(s, t, r)| Message::PreviewLoaded(s, t, r),
        )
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

    fn effective_duration(&self) -> f64 {
        let clip = self.clip_duration();
        if self.mode.supports_reencode_transforms() {
            self.speed.effective_duration(clip)
        } else {
            clip
        }
    }

    fn target_mb(&self) -> Option<f64> {
        match self.mode {
            ExportMode::Discord10Mb => Some(9.5),
            ExportMode::WhatsApp25Mb => Some(24.0),
            ExportMode::CustomMb => self
                .custom_mb_input
                .trim()
                .replace(',', ".")
                .parse::<f64>()
                .ok(),
            _ => None,
        }
    }

    fn export_options(&self) -> ExportOptions {
        ExportOptions {
            mute_audio: self.mute_audio,
            cap_30fps: self.cap_30fps,
            crop: self.crop,
            speed: self.speed,
            volume: self.volume,
        }
    }
}

fn subscription(state: &ClipCut) -> Subscription<Message> {
    let events = event::listen().map(Message::EventOccurred);
    if state.running {
        Subscription::batch([
            events,
            iced::time::every(Duration::from_millis(160)).map(|_| Message::ProgressTick),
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
                return state.trigger_flash("✓ FFmpeg detectado");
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
        Message::FileSelected(Some(path)) => return state.load_file(path),
        Message::FileSelected(None) => {}
        Message::EventOccurred(Event::Window(window::Event::FileHovered(_))) => {
            state.is_drag_hovered = true;
        }
        Message::EventOccurred(Event::Window(window::Event::FilesHoveredLeft)) => {
            state.is_drag_hovered = false;
        }
        Message::EventOccurred(Event::Window(window::Event::FileDropped(path))) => {
            state.is_drag_hovered = false;
            return state.load_file(path);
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
                state.start_secs = if dur > 0.0 {
                    parsed.clamp(0.0, dur)
                } else {
                    parsed.max(0.0)
                };
            }
        }
        Message::EndChanged(v) => {
            state.end_input = v.clone();
            if let Ok(parsed) = parse_timecode(&v) {
                let dur = state.duration_secs();
                state.end_secs = if dur > 0.0 {
                    parsed.clamp(0.0, dur)
                } else {
                    parsed.max(0.0)
                };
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
        Message::RequestPreview(target) => {
            if state.media.is_none() {
                return Task::none();
            }
            let secs = match target {
                PreviewTarget::Start => state.start_secs,
                PreviewTarget::Middle => (state.start_secs + state.end_secs) * 0.5,
                PreviewTarget::End => (state.end_secs - 0.1).max(state.start_secs),
                PreviewTarget::Refresh => state.preview_time_secs.unwrap_or(state.start_secs),
            };
            return state.request_preview_at(secs);
        }
        Message::PreviewLoaded(seq, secs, result) => {
            if seq != state.preview_seq {
                return Task::none();
            }
            state.preview_loading = false;
            state.preview_time_secs = Some(secs);
            match result {
                Ok(bytes) => {
                    state.preview_handle = Some(image::Handle::from_bytes(bytes));
                    state.preview_error = None;
                    return state.trigger_flash("✓ Fotograma actualizado");
                }
                Err(e) => {
                    state.preview_error = Some(e);
                }
            }
        }
        Message::CustomMbChanged(v) => state.custom_mb_input = v,
        Message::ModeSelected(m) => state.mode = m,
        Message::CropSelected(c) => state.crop = c,
        Message::SpeedSelected(s) => state.speed = s,
        Message::VolumeSelected(v) => state.volume = v,
        Message::EncoderSelected(e) => state.selected_encoder = e,
        Message::MuteAudioToggled(v) => state.mute_audio = v,
        Message::Cap30FpsToggled(v) => state.cap_30fps = v,
        Message::ClearFlash(seq) => {
            if seq == state.flash_seq {
                state.flash_msg = None;
            }
        }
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
            let effective_duration = if state.mode.supports_reencode_transforms() {
                options.speed.effective_duration(clip_duration)
            } else {
                clip_duration
            };

            let plan = if let Some(mb) = state.target_mb() {
                match calculate_bitrate_plan(
                    effective_duration,
                    mb,
                    media.height,
                    options.mute_audio,
                ) {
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
            state.flash_msg = None;
            if let Ok(mut p) = state.shared_progress.lock() {
                *p = 0.0;
            }
            let shared_progress = state.shared_progress.clone();
            state.set_status(format!(
                "Exportando {} ({})...",
                out_path.file_name().unwrap_or_default().to_string_lossy(),
                if state.mode == ExportMode::LosslessTrim {
                    "copia directa".to_string()
                } else {
                    state.selected_encoder.short_badge().to_string()
                }
            ));

            return Task::perform(
                async move {
                    run_ffmpeg_job(args, effective_duration, out_path, shared_progress).await
                },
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
                    return state.trigger_flash("✓ Listo");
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
    expected_duration: f64,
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
            if let Some(p) = parse_progress_line(&line, expected_duration) {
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

// ── UI Helpers ───────────────────────────────────────────────────────────────

fn badge_neutral<'a>(label: impl Into<String>) -> Element<'a, Message> {
    container(text(label.into()).size(10).color(theme::TEXT_SECONDARY))
        .padding([3, 8])
        .style(theme::badge_neutral_style)
        .into()
}

fn badge_accent<'a>(label: impl Into<String>, accent: Color) -> Element<'a, Message> {
    container(text(label.into()).size(10).color(accent))
        .padding([3, 8])
        .style(theme::badge_accent_style(accent))
        .into()
}

fn badge_inverted<'a>(label: impl Into<String>) -> Element<'a, Message> {
    container(text(label.into()).size(10).color(theme::CTA_TEXT))
        .padding([2, 7])
        .style(theme::badge_inverted_style)
        .into()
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

fn preset_button(state: &ClipCut, mode: ExportMode) -> Element<'_, Message> {
    let selected = state.mode == mode;
    let is_whatsapp = mode == ExportMode::WhatsApp25Mb;
    let tag: Element<'_, Message> = if is_whatsapp && selected {
        badge_accent(preset_short_tag(mode), theme::SUCCESS)
    } else if selected {
        badge_inverted(preset_short_tag(mode))
    } else if is_whatsapp {
        badge_accent(preset_short_tag(mode), theme::SUCCESS)
    } else {
        badge_neutral(preset_short_tag(mode))
    };

    let mut card_col = column![
        row![
            text(mode.label()).size(12).color(if selected {
                Color::WHITE
            } else {
                theme::TEXT_PRIMARY
            }),
            Space::with_width(Length::Fill),
            tag,
        ]
        .align_y(Alignment::Center)
        .spacing(6),
        text(mode.subtitle()).size(10).color(if selected {
            theme::TEXT_SECONDARY
        } else {
            theme::TEXT_DIM
        }),
    ]
    .spacing(3);

    if mode == ExportMode::CustomMb && selected {
        card_col = card_col.push(
            row![
                text("Límite:").size(10).color(theme::TEXT_SECONDARY),
                text_input("15", &state.custom_mb_input)
                    .on_input(Message::CustomMbChanged)
                    .style(theme::text_input_style)
                    .padding([3, 7])
                    .size(11)
                    .width(Length::Fixed(58.0)),
                text("MB").size(10).color(theme::TEXT_MUTED),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        );
    }

    button(card_col)
        .width(Length::Fill)
        .padding([8, 10])
        .style(theme::preset_card_button(selected, is_whatsapp))
        .on_press(Message::ModeSelected(mode))
        .into()
}

// ── Header ───────────────────────────────────────────────────────────────────

fn view_header(state: &ClipCut) -> Element<'_, Message> {
    // Tamaño fijo (nunca center_y(Length::Fill) dentro de un scrollable).
    let logo = container(text("CC").size(15).color(theme::CTA_TEXT))
        .center_x(Length::Fixed(38.0))
        .center_y(Length::Fixed(38.0))
        .style(theme::brand_icon_style);

    let enc_badge = if state.selected_encoder.is_hardware() {
        badge_inverted(state.selected_encoder.short_badge())
    } else {
        badge_neutral(state.selected_encoder.short_badge())
    };

    let mut header = row![
        logo,
        column![
            row![
                text("ClipCut").size(20).color(theme::TEXT_PRIMARY),
                badge_inverted("v0.3"),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text("Recorte instantáneo y compresión monocromática")
                .size(11)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(1),
        Space::with_width(Length::Fill),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    if let Some(flash) = &state.flash_msg {
        header = header.push(badge_accent(flash.clone(), theme::SUCCESS));
    }

    header = header.push(enc_badge).push(
        button(text("Seleccionar video").size(12))
            .style(theme::secondary_button)
            .padding([8, 14])
            .on_press(Message::PickFile),
    );

    header.into()
}

// ── Left Column: Preview Stage + Timeline ────────────────────────────────────

fn view_preview_stage(state: &ClipCut) -> Element<'_, Message> {
    let stage_content: Element<'_, Message> = if state.is_drag_hovered {
        container(
            column![
                text("Suelta tu video aquí").size(18).color(theme::CTA_BG),
                text("Se cargará con vista previa del fotograma al instante")
                    .size(11)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(6)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(315.0))
        .center_x(Length::Fill)
        .center_y(Length::Fixed(315.0))
        .style(theme::stage_style(true))
        .into()
    } else if let Some(m) = &state.media {
        let preview_body: Element<'_, Message> = if let Some(handle) = &state.preview_handle {
            image(handle.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Contain)
                .into()
        } else if state.preview_loading {
            text("Extrayendo fotograma...")
                .size(12)
                .color(theme::TEXT_MUTED)
                .into()
        } else if let Some(err) = &state.preview_error {
            text(format!("Vista previa no disponible: {}", err))
                .size(11)
                .color(theme::ERROR)
                .into()
        } else {
            text("Sin fotograma cargado")
                .size(12)
                .color(theme::TEXT_DIM)
                .into()
        };

        let monitor = container(preview_body)
            .width(Length::Fill)
            .height(Length::Fixed(315.0))
            .center_x(Length::Fill)
            .center_y(Length::Fixed(315.0))
            .style(theme::stage_style(false));

        let size_mb = m.size_bytes as f64 / (1024.0 * 1024.0);
        let file_name = Path::new(&m.path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&m.path);
        let frame_label = state
            .preview_time_secs
            .map(|t| format!("Frame {}", format_timecode_short(t)))
            .unwrap_or_else(|| "Frame --:--".to_string());

        let meta_row = row![
            text(file_name).size(12).color(theme::TEXT_PRIMARY),
            Space::with_width(Length::Fill),
            badge_neutral(format!("{}×{}", m.width, m.height)),
            badge_neutral(m.video_codec.to_uppercase()),
            badge_neutral(format!("{:.1} MB", size_mb)),
            badge_neutral(format_timecode(m.duration_secs)),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let mut controls = row![
            badge_neutral(frame_label),
            Space::with_width(Length::Fill),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        for (label, target) in [
            ("Ver Inicio", PreviewTarget::Start),
            ("Ver Mitad", PreviewTarget::Middle),
            ("Ver Fin", PreviewTarget::End),
            ("Actualizar", PreviewTarget::Refresh),
        ] {
            let mut b = button(text(label).size(10))
                .padding([5, 9])
                .style(theme::chip_button(false));
            if !state.preview_loading {
                b = b.on_press(Message::RequestPreview(target));
            }
            controls = controls.push(b);
        }

        controls = controls.push(
            button(text("Cambiar video").size(10))
                .padding([5, 10])
                .style(theme::secondary_button)
                .on_press(Message::PickFile),
        );

        container(column![monitor, meta_row, controls].spacing(8).padding(12))
            .width(Length::Fill)
            .style(theme::card_style)
            .into()
    } else {
        container(
            column![
                text("Arrastra un video aquí")
                    .size(17)
                    .color(theme::TEXT_PRIMARY),
                text("MP4 · MKV · MOV · AVI · WebM · FLV")
                    .size(11)
                    .color(theme::TEXT_DIM),
                Space::with_height(Length::Fixed(6.0)),
                button(text("Seleccionar archivo").size(12))
                    .style(theme::primary_cta_button)
                    .padding([8, 16])
                    .on_press(Message::PickFile),
            ]
            .spacing(6)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(315.0))
        .center_x(Length::Fill)
        .center_y(Length::Fixed(315.0))
        .style(theme::stage_style(false))
        .into()
    };

    stage_content
}

fn view_timeline_card(state: &ClipCut) -> Element<'_, Message> {
    let has_media = state.media.is_some() && state.duration_secs() > 0.2;
    let dur = state.duration_secs().max(0.2);

    let full_active = has_media && state.start_secs < 0.3 && (dur - state.end_secs).abs() < 0.3;
    let first30_active =
        has_media && state.start_secs < 0.3 && (state.end_secs - dur.min(30.0)).abs() < 0.3;
    let last30_active = has_media
        && (state.end_secs - dur).abs() < 0.3
        && (state.start_secs - (dur - 30.0).max(0.0)).abs() < 0.3;

    let mut chips = row![
        text("LÍNEA DE TIEMPO").size(10).color(theme::TEXT_MUTED),
        Space::with_width(Length::Fill),
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    for (label, preset, active) in [
        ("Todo", QuickTrim::Full, full_active),
        ("Primeros 30s", QuickTrim::First30, first30_active),
        ("Últimos 30s", QuickTrim::Last30, last30_active),
        ("Mitad", QuickTrim::MiddleHalf, false),
    ] {
        let mut b = button(text(label).size(10))
            .padding([4, 8])
            .style(theme::chip_button(active));
        if has_media {
            b = b.on_press(Message::ApplyQuickTrim(preset));
        }
        chips = chips.push(b);
    }

    let canvas_widget = Timeline::new(
        state.duration_secs(),
        state.start_secs,
        state.end_secs,
        Message::TimelineChanged,
    )
    .view();

    let nudge_btn = |label: &'static str, msg: Message| {
        let mut b = button(text(label).size(10))
            .padding([4, 7])
            .style(theme::chip_button(false));
        if has_media {
            b = b.on_press(msg);
        }
        b
    };

    let dur_box_col = if state.mode.supports_reencode_transforms()
        && state.speed != SpeedPreset::Normal1x
    {
        column![
            text("SALIDA").size(9).color(theme::TEXT_DIM),
            text(format_timecode_short(state.effective_duration()))
                .size(13)
                .color(theme::TEXT_PRIMARY),
            text(format!("de {}", format_timecode_short(state.clip_duration())))
                .size(9)
                .color(theme::TEXT_DIM),
        ]
        .align_x(Alignment::Center)
        .spacing(1)
    } else {
        column![
            text("DURACIÓN").size(9).color(theme::TEXT_DIM),
            text(format_timecode_short(state.clip_duration()))
                .size(14)
                .color(theme::TEXT_PRIMARY),
        ]
        .align_x(Alignment::Center)
        .spacing(1)
    };

    let controls_row = row![
        column![
            row![
                text("Inicio").size(11).color(theme::TEXT_SECONDARY),
                Space::with_width(Length::Fill),
                nudge_btn("-1s", Message::NudgeStart(-1.0)),
                text_input("00:00:00", &state.start_input)
                    .on_input(Message::StartChanged)
                    .style(theme::text_input_style)
                    .padding([4, 7])
                    .size(11)
                    .width(Length::Fixed(78.0)),
                nudge_btn("+1s", Message::NudgeStart(1.0)),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
            slider(
                0.0..=dur,
                state.start_secs.clamp(0.0, dur),
                Message::StartSliderChanged
            )
            .step(0.1)
            .style(theme::slider_style),
        ]
        .spacing(5)
        .width(Length::Fill),
        container(dur_box_col)
            .padding([6, 12])
            .style(theme::inner_box_style),
        column![
            row![
                text("Fin").size(11).color(theme::TEXT_SECONDARY),
                Space::with_width(Length::Fill),
                nudge_btn("-1s", Message::NudgeEnd(-1.0)),
                text_input("00:00:30", &state.end_input)
                    .on_input(Message::EndChanged)
                    .style(theme::text_input_style)
                    .padding([4, 7])
                    .size(11)
                    .width(Length::Fixed(78.0)),
                nudge_btn("+1s", Message::NudgeEnd(1.0)),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
            slider(
                0.0..=dur,
                state.end_secs.clamp(0.0, dur),
                Message::EndSliderChanged
            )
            .step(0.1)
            .style(theme::slider_style),
        ]
        .spacing(5)
        .width(Length::Fill),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    container(
        column![chips, canvas_widget, controls_row]
            .spacing(6)
            .padding([12, 14]),
    )
    .width(Length::Fill)
    .style(theme::card_style)
    .into()
}

// ── Right Column: Presets, Pro Transforms, Budget & Encoder ──────────────────

fn view_presets_card(state: &ClipCut) -> Element<'_, Message> {
    let grid = column![
        text("PRESET DE EXPORTACIÓN")
            .size(10)
            .color(theme::TEXT_MUTED),
        row![
            preset_button(state, ExportMode::LosslessTrim),
            preset_button(state, ExportMode::Discord10Mb),
        ]
        .spacing(8),
        row![
            preset_button(state, ExportMode::WhatsApp25Mb),
            preset_button(state, ExportMode::CustomMb),
        ]
        .spacing(8),
        row![
            preset_button(state, ExportMode::AudioMp3),
            preset_button(state, ExportMode::AudioOpus),
        ]
        .spacing(8),
        row![
            preset_button(state, ExportMode::Gif),
            Space::with_width(Length::Fill),
        ]
        .spacing(8),
    ]
    .spacing(7)
    .padding(12);

    container(grid)
        .width(Length::Fill)
        .style(theme::card_style)
        .into()
}

fn view_transforms_card(state: &ClipCut) -> Element<'_, Message> {
    let reencode_ok = state.mode.supports_reencode_transforms();
    let is_audio_only = state.mode.is_audio_only();

    let mut crop_row = row![
        text("Formato")
            .size(11)
            .color(theme::TEXT_SECONDARY)
            .width(Length::Fixed(64.0)),
    ]
    .spacing(5)
    .align_y(Alignment::Center);
    for c in AspectCrop::all() {
        let mut b = button(text(c.label()).size(10))
            .padding([4, 9])
            .style(theme::chip_button(state.crop == *c && reencode_ok && !is_audio_only));
        if reencode_ok && !is_audio_only {
            b = b.on_press(Message::CropSelected(*c));
        }
        crop_row = crop_row.push(b);
    }

    let mut speed_row = row![
        text("Velocidad")
            .size(11)
            .color(theme::TEXT_SECONDARY)
            .width(Length::Fixed(64.0)),
    ]
    .spacing(5)
    .align_y(Alignment::Center);
    for s in SpeedPreset::all() {
        let mut b = button(text(s.label()).size(10))
            .padding([4, 9])
            .style(theme::chip_button(state.speed == *s && reencode_ok));
        if reencode_ok {
            b = b.on_press(Message::SpeedSelected(*s));
        }
        speed_row = speed_row.push(b);
    }

    let mut vol_row = row![
        text("Volumen")
            .size(11)
            .color(theme::TEXT_SECONDARY)
            .width(Length::Fixed(64.0)),
    ]
    .spacing(5)
    .align_y(Alignment::Center);
    let vol_enabled = reencode_ok && !state.mute_audio && state.mode != ExportMode::Gif;
    for v in VolumeLevel::all() {
        let mut b = button(text(v.label()).size(10))
            .padding([4, 9])
            .style(theme::chip_button(state.volume == *v && vol_enabled));
        if vol_enabled {
            b = b.on_press(Message::VolumeSelected(*v));
        }
        vol_row = vol_row.push(b);
    }

    let checks_row = row![
        checkbox("Quitar audio (+calidad)", state.mute_audio)
            .on_toggle(Message::MuteAudioToggled)
            .size(15)
            .text_size(11)
            .style(theme::checkbox_style),
        Space::with_width(Length::Fixed(10.0)),
        checkbox("Limitar 30 FPS", state.cap_30fps)
            .on_toggle(Message::Cap30FpsToggled)
            .size(15)
            .text_size(11)
            .style(theme::checkbox_style),
    ]
    .align_y(Alignment::Center);

    let mut col = column![
        text("TRANSFORMACIÓN Y AUDIO PRO")
            .size(10)
            .color(theme::TEXT_MUTED),
        crop_row,
        speed_row,
        vol_row,
        checks_row,
    ]
    .spacing(8)
    .padding(12);

    if !reencode_ok {
        col = col.push(
            container(
                text("Sin pérdida (-c copy): formato, velocidad y volumen solo aplican en modos recodificados.")
                    .size(10)
                    .color(theme::TEXT_SECONDARY),
            )
            .padding([6, 9])
            .width(Length::Fill)
            .style(theme::notice_box_style),
        );
    } else if is_audio_only {
        col = col.push(
            container(
                text("Modo solo audio: formato y 30 FPS se omiten; velocidad y volumen sí se aplican.")
                    .size(10)
                    .color(theme::TEXT_SECONDARY),
            )
            .padding([6, 9])
            .width(Length::Fill)
            .style(theme::notice_box_style),
        );
    }

    container(col)
        .width(Length::Fill)
        .style(theme::card_style)
        .into()
}

fn view_budget_card(state: &ClipCut) -> Element<'_, Message> {
    let is_compressed = state.mode.is_compressed();
    let enc_badge = if state.selected_encoder.is_hardware() {
        badge_inverted(state.selected_encoder.short_badge())
    } else {
        badge_neutral(state.selected_encoder.short_badge())
    };

    let mut col = column![
        row![
            text("PRESUPUESTO Y ENCODER")
                .size(10)
                .color(theme::TEXT_MUTED),
            Space::with_width(Length::Fill),
            enc_badge,
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(8)
    .padding(12);

    if is_compressed {
        let orig_mb = state
            .media
            .as_ref()
            .map(|m| m.size_bytes as f64 / (1024.0 * 1024.0));
        let target_mb = state.target_mb();
        let eff_dur = state.effective_duration();
        let source_h = state.media.as_ref().map(|m| m.height).unwrap_or(0);
        let plan_opt = target_mb
            .and_then(|mb| calculate_bitrate_plan(eff_dur, mb, source_h, state.mute_audio).ok());

        let header = match (orig_mb, target_mb) {
            (Some(orig), Some(tgt)) => row![
                text(format!("{:.1} MB", orig))
                    .size(12)
                    .color(theme::TEXT_MUTED),
                text("→").size(12).color(theme::TEXT_DIM),
                text(format!("{:.1} MB objetivo", tgt))
                    .size(12)
                    .color(theme::TEXT_PRIMARY),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            (None, Some(tgt)) => row![
                text(format!("Objetivo {:.1} MB", tgt))
                    .size(12)
                    .color(theme::TEXT_PRIMARY),
            ],
            _ => row![text("MB inválido").size(12).color(theme::ERROR)],
        };

        if let Some(plan) = plan_opt {
            let total = (plan.video_kbps + plan.audio_kbps).max(1);
            let video_parts = ((plan.video_kbps as f32 / total as f32) * 100.0)
                .round()
                .clamp(1.0, 100.0) as u16;
            let audio_parts = 100u16.saturating_sub(video_parts);

            let mut split_bar = row![container(Space::with_height(Length::Fixed(8.0)))
                .width(Length::FillPortion(video_parts))
                .style(theme::bitrate_video_bar_style(audio_parts == 0))];
            if audio_parts > 0 {
                split_bar = split_bar.push(
                    container(Space::with_height(Length::Fixed(8.0)))
                        .width(Length::FillPortion(audio_parts))
                        .style(theme::bitrate_audio_bar_style),
                );
            }

            let res_txt = match plan.scale_height {
                Some(h) => format!("Escala {}p", h),
                None => "Res. original".to_string(),
            };

            let mut stats = row![
                text(format!("Video {} kbps", plan.video_kbps))
                    .size(11)
                    .color(theme::TEXT_PRIMARY),
                text("·").size(11).color(theme::TEXT_DIM),
                text(if plan.muted || plan.audio_kbps == 0 {
                    "Sin audio".to_string()
                } else {
                    format!("Audio {} kbps", plan.audio_kbps)
                })
                .size(11)
                .color(theme::TEXT_MUTED),
                Space::with_width(Length::Fill),
                badge_neutral(res_txt),
            ]
            .spacing(6)
            .align_y(Alignment::Center);

            if state.speed != SpeedPreset::Normal1x {
                stats = stats.push(badge_neutral(state.speed.label()));
            }

            col = col.push(
                container(column![header, split_bar, stats].spacing(7))
                    .padding([9, 10])
                    .width(Length::Fill)
                    .style(theme::inner_box_style),
            );
        } else {
            col = col.push(
                container(
                    column![
                        header,
                        text("Carga un video y define un tramo válido para calcular bitrate.")
                            .size(11)
                            .color(theme::TEXT_DIM),
                    ]
                    .spacing(4),
                )
                .padding([9, 10])
                .width(Length::Fill)
                .style(theme::inner_box_style),
            );
        }
    } else {
        let info_text = match state.mode {
            ExportMode::LosslessTrim => "Copia directa (-c copy) con duración exacta (-t). Instantáneo y sin pérdida.".to_string(),
            ExportMode::AudioMp3 => "Extrae audio en MP3 (libmp3lame · 192 kbps).".to_string(),
            ExportMode::AudioOpus => "Extrae audio en Opus (libopus · 96 kbps).".to_string(),
            ExportMode::Gif => "Paleta Lanczos adaptativa a 15 FPS y 640 px de ancho.".to_string(),
            _ => String::new(),
        };
        col = col.push(
            container(text(info_text).size(11).color(theme::TEXT_SECONDARY))
                .padding([8, 10])
                .width(Length::Fill)
                .style(theme::inner_box_style),
        );
    }

    col = col.push(
        pick_list(
            state.encoders.as_slice(),
            Some(state.selected_encoder),
            Message::EncoderSelected,
        )
        .width(Length::Fill)
        .padding([7, 10])
        .text_size(12)
        .style(theme::pick_list_style)
        .menu_style(theme::pick_list_menu_style),
    );

    container(col)
        .width(Length::Fill)
        .style(theme::card_style)
        .into()
}

// ── Bottom Export Dock ───────────────────────────────────────────────────────

fn view_action_dock(state: &ClipCut) -> Element<'_, Message> {
    let pct = (state.progress.clamp(0.0, 1.0)) * 100.0;
    let is_done = state.last_output.is_some() && !state.running && pct >= 99.9;
    let pct_label = if state.running {
        format!("{:.1}%", pct)
    } else if is_done {
        "100%".to_string()
    } else {
        "0%".to_string()
    };

    let cta_label = if state.running {
        format!("EXPORTANDO {:.0}%", pct)
    } else {
        "EXPORTAR CLIP".to_string()
    };

    let can_export = !state.running && state.ffmpeg_ok && state.media.is_some();
    let mut export_btn = button(
        text(cta_label)
            .size(12)
            .color(if can_export {
                theme::CTA_TEXT
            } else {
                theme::TEXT_DIM
            }),
    )
    .style(theme::primary_cta_button)
    .padding([10, 22]);
    if can_export {
        export_btn = export_btn.on_press(Message::RunExport);
    }

    let status_color = if state.status_is_error {
        theme::ERROR
    } else if is_done {
        theme::SUCCESS
    } else {
        theme::TEXT_SECONDARY
    };

    let progress_col = column![
        row![
            text(&state.status).size(11).color(status_color),
            Space::with_width(Length::Fill),
            text(pct_label).size(11).color(if is_done {
                theme::SUCCESS
            } else {
                theme::TEXT_PRIMARY
            }),
        ]
        .align_y(Alignment::Center),
        progress_bar(0.0..=1.0, state.progress.clamp(0.0, 1.0))
            .height(6)
            .style(theme::progress_bar_style(is_done)),
    ]
    .spacing(5)
    .width(Length::Fill);

    let mut dock_row = row![export_btn, progress_col]
        .spacing(14)
        .align_y(Alignment::Center);

    if state.last_output.is_some() && !state.running {
        dock_row = dock_row
            .push(
                button(text("Abrir video").size(11))
                    .style(theme::success_button)
                    .padding([8, 12])
                    .on_press(Message::OpenVideo),
            )
            .push(
                button(text("Mostrar en carpeta").size(11))
                    .style(theme::secondary_button)
                    .padding([8, 12])
                    .on_press(Message::OpenOutputFolder),
            );
    }

    container(dock_row)
        .padding([11, 14])
        .width(Length::Fill)
        .style(theme::dock_style)
        .into()
}

// ── Root Layout (2 Columnas Responsivo, max_width 1360) ──────────────────────

fn view(state: &ClipCut) -> Element<'_, Message> {
    let mut inner = column![view_header(state)].spacing(12);

    if !state.ffmpeg_ok {
        inner = inner.push(
            container(
                row![
                    column![
                        text("FFmpeg no está instalado o no está en PATH")
                            .size(12)
                            .color(theme::ERROR),
                        text("Instálalo desde PowerShell: winget install Gyan.FFmpeg")
                            .size(11)
                            .color(theme::TEXT_PRIMARY),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    button(text("Volver a comprobar").size(11))
                        .style(theme::secondary_button)
                        .padding([6, 12])
                        .on_press(Message::RecheckFfmpeg),
                ]
                .align_y(Alignment::Center)
                .padding([10, 14]),
            )
            .width(Length::Fill)
            .style(theme::warning_card_style),
        );
    }

    let left_col = column![view_preview_stage(state), view_timeline_card(state)]
        .spacing(12)
        .width(Length::FillPortion(6));

    let right_col = column![
        view_presets_card(state),
        view_transforms_card(state),
        view_budget_card(state),
    ]
    .spacing(12)
    .width(Length::FillPortion(4));

    let workspace = row![left_col, right_col]
        .spacing(12)
        .align_y(Alignment::Start);

    inner = inner.push(workspace).push(view_action_dock(state));

    let centered = container(inner.padding([16, 20]))
        .max_width(1360.0)
        .width(Length::Fill);

    let body = scrollable(
        container(centered)
            .width(Length::Fill)
            .center_x(Length::Fill),
    )
    .style(theme::scrollable_style)
    .width(Length::Fill)
    .height(Length::Fill);

    container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_background)
        .into()
}
