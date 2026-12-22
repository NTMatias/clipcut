mod bitrate;
mod encoder;
mod probe;

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use iced::widget::{button, column, container, pick_list, progress_bar, row, text, text_input, Space};
use iced::{color, event, Alignment, Background, Border, Element, Event, Length, Subscription, Task, Theme};
use tokio::io::{AsyncBufReadExt, BufReader};

use bitrate::{calculate_bitrate_plan, format_timecode, parse_timecode};
use encoder::{
    build_ffmpeg_args, detect_encoders, parse_progress_line, suggested_output_path, ExportMode,
    VideoEncoder,
};
use probe::{check_ffmpeg_available, probe_media, MediaInfo};

fn main() -> iced::Result {
    iced::application("ClipCut — Recorte Lossless y Compresor Discord 10 MB", update, view)
        .theme(|_| Theme::Dark)
        .subscription(subscription)
        .window_size((920.0, 650.0))
        .run_with(ClipCut::new)
}

#[derive(Debug, Clone)]
enum Message {
    PickFile,
    FileSelected(Option<PathBuf>),
    EventOccurred(Event),
    StartChanged(String),
    EndChanged(String),
    CustomMbChanged(String),
    ModeSelected(ExportMode),
    EncoderSelected(VideoEncoder),
    RunExport,
    ExportFinished(Result<PathBuf, String>),
    ProgressTick,
    OpenOutputFolder,
    RecheckFfmpeg,
}

struct ClipCut {
    ffmpeg_ok: bool,
    encoders: Vec<VideoEncoder>,
    selected_encoder: VideoEncoder,
    mode: ExportMode,
    media: Option<MediaInfo>,
    start_input: String,
    end_input: String,
    custom_mb_input: String,
    running: bool,
    progress: f32,
    shared_progress: Arc<Mutex<f32>>,
    last_output: Option<PathBuf>,
    status: String,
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
            "Arrastra un video aquí o selecciona un archivo para empezar.".to_string()
        } else {
            "FFmpeg no detectado en PATH. Instálalo con: winget install Gyan.FFmpeg".to_string()
        };

        (
            Self {
                ffmpeg_ok,
                encoders,
                selected_encoder,
                mode: ExportMode::Discord10Mb,
                media: None,
                start_input: "00:00:00".to_string(),
                end_input: "00:00:00".to_string(),
                custom_mb_input: "15".to_string(),
                running: false,
                progress: 0.0,
                shared_progress: Arc::new(Mutex::new(0.0)),
                last_output: None,
                status,
            },
            Task::none(),
        )
    }

    fn load_file(&mut self, path: PathBuf) {
        if !self.ffmpeg_ok {
            self.status = "Instala FFmpeg primero: winget install Gyan.FFmpeg".to_string();
            return;
        }
        match probe_media(&path) {
            Ok(info) => {
                self.start_input = "00:00:00".to_string();
                self.end_input = format_timecode(info.duration_secs);
                self.status = format!("Archivo cargado: {}", path.display());
                self.last_output = None;
                self.progress = 0.0;
                self.media = Some(info);
            }
            Err(e) => {
                self.status = format!("Error analizando video: {}", e);
            }
        }
    }

    fn target_mb(&self) -> Option<f64> {
        match self.mode {
            ExportMode::Discord10Mb => Some(9.5),
            ExportMode::WhatsApp25Mb => Some(24.0),
            ExportMode::CustomMb => self.custom_mb_input.trim().parse::<f64>().ok(),
            _ => None,
        }
    }
}

fn subscription(state: &ClipCut) -> Subscription<Message> {
    let events = event::listen().map(Message::EventOccurred);
    if state.running {
        Subscription::batch([
            events,
            iced::time::every(Duration::from_millis(250)).map(|_| Message::ProgressTick),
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
                state.status = "FFmpeg detectado correctamente.".to_string();
            } else {
                state.status = "Aún no se encuentra ffmpeg/ffprobe en PATH.".to_string();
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
        Message::EventOccurred(Event::Window(iced::window::Event::FileDropped(path))) => {
            state.load_file(path);
        }
        Message::EventOccurred(_) => {}
        Message::StartChanged(v) => state.start_input = v,
        Message::EndChanged(v) => state.end_input = v,
        Message::CustomMbChanged(v) => state.custom_mb_input = v,
        Message::ModeSelected(m) => state.mode = m,
        Message::EncoderSelected(e) => state.selected_encoder = e,
        Message::RunExport => {
            let Some(media) = state.media.clone() else {
                state.status = "Primero selecciona un archivo de video.".to_string();
                return Task::none();
            };
            let start = match parse_timecode(&state.start_input) {
                Ok(v) => v,
                Err(e) => {
                    state.status = e;
                    return Task::none();
                }
            };
            let end = match parse_timecode(&state.end_input) {
                Ok(v) => v,
                Err(e) => {
                    state.status = e;
                    return Task::none();
                }
            };
            if end <= start {
                state.status = "El tiempo final debe ser mayor al tiempo inicial.".to_string();
                return Task::none();
            }
            let clip_duration = end - start;
            let plan = if let Some(mb) = state.target_mb() {
                match calculate_bitrate_plan(clip_duration, mb, media.height) {
                    Ok(p) => Some(p),
                    Err(e) => {
                        state.status = e;
                        return Task::none();
                    }
                }
            } else if matches!(state.mode, ExportMode::CustomMb) {
                state.status = "Ingresa un tamaño objetivo válido en MB.".to_string();
                return Task::none();
            } else {
                None
            };

            let out_path = suggested_output_path(&PathBuf::from(&media.path), state.mode);
            let out_str = out_path.to_string_lossy().to_string();
            let args = build_ffmpeg_args(
                &media.path,
                &out_str,
                start,
                end,
                state.mode,
                state.selected_encoder,
                plan.as_ref(),
            );

            state.running = true;
            state.progress = 0.0;
            if let Ok(mut p) = state.shared_progress.lock() {
                *p = 0.0;
            }
            let shared_progress = state.shared_progress.clone();
            state.status = format!("Exportando a {}...", out_path.file_name().unwrap_or_default().to_string_lossy());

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
                    state.status = format!(
                        "Completado: {} ({:.2} MB)",
                        path.file_name().unwrap_or_default().to_string_lossy(),
                        size_mb
                    );
                    state.last_output = Some(path);
                }
                Err(e) => {
                    state.status = format!("Error exportando: {}", e);
                }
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
    let mut child = tokio::process::Command::new("ffmpeg")
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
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
        Err(err.trim().to_string())
    }
}

fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(color!(0x181c24))),
        border: Border {
            color: color!(0x2a3140),
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

fn view(state: &ClipCut) -> Element<'_, Message> {
    let header = row![
        column![
            text("ClipCut").size(24).color(color!(0x7dd3fc)),
            text("Recorte sin pérdida y compresión exacta para Discord / WhatsApp")
                .size(12)
                .color(color!(0x94a3b8)),
        ]
        .spacing(2),
        Space::with_width(Length::Fill),
        button(text("Seleccionar video").size(13))
            .style(button::primary)
            .padding([9, 16])
            .on_press(Message::PickFile),
    ]
    .align_y(Alignment::Center);

    let mut content = column![header].spacing(14).padding(20);

    if !state.ffmpeg_ok {
        content = content.push(
            container(
                row![
                    column![
                        text("FFmpeg no está instalado o no está en PATH")
                            .size(14)
                            .color(color!(0xfbbf24)),
                        text("Instálalo con PowerShell: winget install Gyan.FFmpeg")
                            .size(12)
                            .color(color!(0xe2e8f0)),
                    ]
                    .spacing(4)
                    .width(Length::Fill),
                    button(text("Volver a comprobar").size(12))
                        .style(button::secondary)
                        .on_press(Message::RecheckFfmpeg),
                ]
                .align_y(Alignment::Center)
                .padding(12),
            )
            .width(Length::Fill)
            .style(card_style),
        );
    }

    let media_card = if let Some(m) = &state.media {
        let size_mb = m.size_bytes as f64 / (1024.0 * 1024.0);
        container(
            column![
                text(&m.path).size(13).color(color!(0xf8fafc)),
                text(format!(
                    "Duración: {}  |  Resolución: {}x{}  |  Tamaño: {:.2} MB  |  Video: {}  |  Audio: {}  |  Bitrate: {} kbps",
                    format_timecode(m.duration_secs),
                    m.width,
                    m.height,
                    size_mb,
                    m.video_codec,
                    m.audio_codec,
                    m.bitrate_kbps
                ))
                .size(12)
                .color(color!(0x94a3b8)),
            ]
            .spacing(6)
            .padding(14),
        )
    } else {
        container(
            column![
                text("Arrastra un archivo de video aquí")
                    .size(16)
                    .color(color!(0xcbd5e1)),
                text("Soporta MP4, MKV, MOV, AVI, WebM, FLV")
                    .size(12)
                    .color(color!(0x64748b)),
            ]
            .align_x(Alignment::Center)
            .spacing(6)
            .padding(28),
        )
    };
    content = content.push(media_card.width(Length::Fill).style(card_style));

    let trim_row = container(
        row![
            column![
                text("Inicio (HH:MM:SS o seg)").size(12).color(color!(0x94a3b8)),
                text_input("00:00:00", &state.start_input)
                    .on_input(Message::StartChanged)
                    .padding(8),
            ]
            .spacing(4)
            .width(Length::Fill),
            column![
                text("Fin (HH:MM:SS o seg)").size(12).color(color!(0x94a3b8)),
                text_input("00:00:30", &state.end_input)
                    .on_input(Message::EndChanged)
                    .padding(8),
            ]
            .spacing(4)
            .width(Length::Fill),
        ]
        .spacing(16)
        .padding(14),
    )
    .width(Length::Fill)
    .style(card_style);
    content = content.push(trim_row);

    let mut mode_col = column![
        text("Modo de exportación").size(12).color(color!(0x94a3b8)),
        pick_list(ExportMode::all(), Some(state.mode), Message::ModeSelected)
            .width(Length::Fill)
            .padding(8),
    ]
    .spacing(4)
    .width(Length::Fill);

    if state.mode == ExportMode::CustomMb {
        mode_col = mode_col.push(
            text_input("Tamaño en MB (ej. 15)", &state.custom_mb_input)
                .on_input(Message::CustomMbChanged)
                .padding(8),
        );
    }

    let enc_col = column![
        text("Codificador (GPU / CPU)").size(12).color(color!(0x94a3b8)),
        pick_list(
            state.encoders.as_slice(),
            Some(state.selected_encoder),
            Message::EncoderSelected
        )
        .width(Length::Fill)
        .padding(8),
    ]
    .spacing(4)
    .width(Length::Fill);

    content = content.push(
        container(row![mode_col, enc_col].spacing(16).padding(14))
            .width(Length::Fill)
            .style(card_style),
    );

    if let (Some(media), Some(target_mb)) = (&state.media, state.target_mb()) {
        if let (Ok(s), Ok(e)) = (parse_timecode(&state.start_input), parse_timecode(&state.end_input)) {
            if let Ok(plan) = calculate_bitrate_plan(e - s, target_mb, media.height) {
                let res_hint = plan
                    .scale_height
                    .map(|h| format!("Reescalado automático a {}p", h))
                    .unwrap_or_else(|| "Mantiene resolución original".to_string());
                content = content.push(
                    container(
                        text(format!(
                            "Plan calculado: Video {} kbps + Audio {} kbps  ·  Objetivo {:.1} MB  ·  {}",
                            plan.video_kbps, plan.audio_kbps, target_mb, res_hint
                        ))
                        .size(12)
                        .color(color!(0x38bdf8)),
                    )
                    .padding([10, 14])
                    .width(Length::Fill)
                    .style(card_style),
                );
            }
        }
    }

    let action_btn = button(text(if state.running { "Procesando..." } else { "Exportar clip" }).size(14))
        .style(button::primary)
        .padding([11, 22]);
    let action_btn = if state.running || !state.ffmpeg_ok || state.media.is_none() {
        action_btn
    } else {
        action_btn.on_press(Message::RunExport)
    };

    let mut action_row = row![action_btn, Space::with_width(Length::Fill)].align_y(Alignment::Center);
    if state.last_output.is_some() {
        action_row = action_row.push(
            button(text("Mostrar en carpeta").size(13))
                .style(button::secondary)
                .padding([10, 16])
                .on_press(Message::OpenOutputFolder),
        );
    }

    content = content
        .push(action_row)
        .push(progress_bar(0.0..=1.0, state.progress).height(8))
        .push(text(&state.status).size(12).color(color!(0xe2e8f0)));

    content.into()
}
