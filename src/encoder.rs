use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::bitrate::BitratePlan;

#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoEncoder {
    Nvenc,
    Qsv,
    Amf,
    X264,
}

impl VideoEncoder {
    pub fn codec_name(self) -> &'static str {
        match self {
            VideoEncoder::Nvenc => "h264_nvenc",
            VideoEncoder::Qsv => "h264_qsv",
            VideoEncoder::Amf => "h264_amf",
            VideoEncoder::X264 => "libx264",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            VideoEncoder::Nvenc => "NVIDIA NVENC (h264_nvenc)",
            VideoEncoder::Qsv => "Intel QSV (h264_qsv)",
            VideoEncoder::Amf => "AMD AMF (h264_amf)",
            VideoEncoder::X264 => "CPU x264 (libx264)",
        }
    }

    pub fn short_badge(self) -> &'static str {
        match self {
            VideoEncoder::Nvenc => "GPU NVENC",
            VideoEncoder::Qsv => "GPU QSV",
            VideoEncoder::Amf => "GPU AMF",
            VideoEncoder::X264 => "CPU x264",
        }
    }

    pub fn is_hardware(self) -> bool {
        !matches!(self, VideoEncoder::X264)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportMode {
    LosslessTrim,
    Discord10Mb,
    WhatsApp25Mb,
    CustomMb,
    AudioMp3,
    AudioOpus,
    Gif,
}

impl ExportMode {
    #[allow(dead_code)]
    pub fn all() -> &'static [ExportMode] {
        &[
            ExportMode::LosslessTrim,
            ExportMode::Discord10Mb,
            ExportMode::WhatsApp25Mb,
            ExportMode::CustomMb,
            ExportMode::AudioMp3,
            ExportMode::AudioOpus,
            ExportMode::Gif,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            ExportMode::LosslessTrim => "Recorte sin pérdida",
            ExportMode::Discord10Mb => "Discord <10 MB",
            ExportMode::WhatsApp25Mb => "WhatsApp <25 MB",
            ExportMode::CustomMb => "Tamaño custom",
            ExportMode::AudioMp3 => "Audio MP3",
            ExportMode::AudioOpus => "Audio Opus",
            ExportMode::Gif => "GIF HD",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            ExportMode::LosslessTrim => "Instantáneo · Sin pérdida",
            ExportMode::Discord10Mb => "9.5 MB · Listo para chat",
            ExportMode::WhatsApp25Mb => "24 MB · Correo / WA",
            ExportMode::CustomMb => "Elige el límite en MB",
            ExportMode::AudioMp3 => "Solo audio · 192 kbps",
            ExportMode::AudioOpus => "Solo audio · 96 kbps",
            ExportMode::Gif => "15 FPS · Paleta HD",
        }
    }

    pub fn is_compressed(self) -> bool {
        matches!(
            self,
            ExportMode::Discord10Mb | ExportMode::WhatsApp25Mb | ExportMode::CustomMb
        )
    }

    pub fn extension(self) -> &'static str {
        match self {
            ExportMode::LosslessTrim
            | ExportMode::Discord10Mb
            | ExportMode::WhatsApp25Mb
            | ExportMode::CustomMb => "mp4",
            ExportMode::AudioMp3 => "mp3",
            ExportMode::AudioOpus => "opus",
            ExportMode::Gif => "gif",
        }
    }
}

impl std::fmt::Display for ExportMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

impl std::fmt::Display for VideoEncoder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExportOptions {
    pub mute_audio: bool,
    pub cap_30fps: bool,
}

fn probe_hardware_encoder(encoder: VideoEncoder) -> bool {
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "lavfi",
        "-i",
        "color=black:s=256x256:d=0.1",
        "-frames:v",
        "1",
        "-c:v",
        encoder.codec_name(),
        "-f",
        "null",
        "-",
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    cmd.output().map(|o| o.status.success()).unwrap_or(false)
}

/// Sondeo real en runtime (codifica 1 frame en memoria) para devolver únicamente
/// encoders de hardware que realmente funcionan en este equipo, más `VideoEncoder::X264`.
pub fn detect_encoders() -> Vec<VideoEncoder> {
    let mut found = Vec::new();
    for enc in [VideoEncoder::Nvenc, VideoEncoder::Qsv, VideoEncoder::Amf] {
        if probe_hardware_encoder(enc) {
            found.push(enc);
        }
    }
    found.push(VideoEncoder::X264);
    found
}

#[allow(dead_code)]
pub fn detect_encoders_from_text(text: &str) -> Vec<VideoEncoder> {
    let mut found = Vec::new();
    for (needle, enc) in [
        ("h264_nvenc", VideoEncoder::Nvenc),
        ("h264_qsv", VideoEncoder::Qsv),
        ("h264_amf", VideoEncoder::Amf),
        ("libx264", VideoEncoder::X264),
    ] {
        if text.contains(needle) {
            found.push(enc);
        }
    }
    if found.is_empty() {
        found.push(VideoEncoder::X264);
    }
    found
}

pub fn suggested_output_path(input: &Path, mode: ExportMode) -> PathBuf {
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("clip");
    let parent = input.parent().unwrap_or_else(|| Path::new("."));
    let suffix = match mode {
        ExportMode::LosslessTrim => "trim",
        ExportMode::Discord10Mb => "discord_10mb",
        ExportMode::WhatsApp25Mb => "whatsapp_25mb",
        ExportMode::CustomMb => "compressed",
        ExportMode::AudioMp3 => "audio",
        ExportMode::AudioOpus => "audio",
        ExportMode::Gif => "clip",
    };
    parent.join(format!("{}_{}.{}", stem, suffix, mode.extension()))
}

pub fn build_ffmpeg_args(
    input: &str,
    output: &str,
    start_secs: f64,
    end_secs: f64,
    mode: ExportMode,
    encoder: VideoEncoder,
    plan: Option<&BitratePlan>,
    options: ExportOptions,
) -> Vec<String> {
    let clamped_start = start_secs.max(0.0);
    let mut args = vec![
        "-y".to_string(),
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-progress".to_string(),
        "pipe:1".to_string(),
        "-ss".to_string(),
        format!("{:.3}", clamped_start),
    ];

    // Al colocar `-ss` antes de `-i` (búsqueda rápida por keyframe),
    // se debe usar `-t <duración>` y NO `-to <fin>`.
    if end_secs > clamped_start {
        let clip_duration = end_secs - clamped_start;
        args.push("-t".to_string());
        args.push(format!("{:.3}", clip_duration));
    }

    args.push("-i".to_string());
    args.push(input.to_string());

    match mode {
        ExportMode::LosslessTrim => {
            args.extend([
                "-c".to_string(),
                "copy".to_string(),
                "-avoid_negative_ts".to_string(),
                "make_zero".to_string(),
            ]);
            if options.mute_audio {
                args.push("-an".to_string());
            }
        }
        ExportMode::Discord10Mb | ExportMode::WhatsApp25Mb | ExportMode::CustomMb => {
            let p = plan.expect("BitratePlan requerido para modo compresión");
            args.extend(["-c:v".to_string(), encoder.codec_name().to_string()]);
            match encoder {
                VideoEncoder::Qsv => args.extend([
                    "-preset".to_string(),
                    "veryfast".to_string(),
                    "-pix_fmt".to_string(),
                    "nv12".to_string(),
                ]),
                VideoEncoder::Nvenc => args.extend([
                    "-preset".to_string(),
                    "p4".to_string(),
                    "-pix_fmt".to_string(),
                    "yuv420p".to_string(),
                ]),
                VideoEncoder::Amf => args.extend([
                    "-quality".to_string(),
                    "balanced".to_string(),
                    "-pix_fmt".to_string(),
                    "yuv420p".to_string(),
                ]),
                VideoEncoder::X264 => args.extend([
                    "-preset".to_string(),
                    "fast".to_string(),
                    "-profile:v".to_string(),
                    "high".to_string(),
                    "-pix_fmt".to_string(),
                    "yuv420p".to_string(),
                ]),
            }

            args.extend([
                "-b:v".to_string(),
                format!("{}k", p.video_kbps),
                "-maxrate".to_string(),
                format!("{}k", p.video_kbps),
                "-bufsize".to_string(),
                format!("{}k", p.video_kbps * 2),
            ]);

            if options.mute_audio || p.muted || p.audio_kbps == 0 {
                args.push("-an".to_string());
            } else {
                args.extend([
                    "-c:a".to_string(),
                    "aac".to_string(),
                    "-b:a".to_string(),
                    format!("{}k", p.audio_kbps),
                ]);
            }

            let mut filters = Vec::new();
            if options.cap_30fps {
                filters.push("fps=30".to_string());
            }
            if let Some(h) = p.scale_height {
                filters.push(format!("scale=-2:{}", h));
            }
            if !filters.is_empty() {
                args.extend(["-vf".to_string(), filters.join(",")]);
            }

            args.extend(["-movflags".to_string(), "+faststart".to_string()]);
        }
        ExportMode::AudioMp3 => {
            args.extend([
                "-vn".to_string(),
                "-c:a".to_string(),
                "libmp3lame".to_string(),
                "-b:a".to_string(),
                "192k".to_string(),
            ]);
        }
        ExportMode::AudioOpus => {
            args.extend([
                "-vn".to_string(),
                "-c:a".to_string(),
                "libopus".to_string(),
                "-b:a".to_string(),
                "96k".to_string(),
            ]);
        }
        ExportMode::Gif => {
            args.extend([
                "-vf".to_string(),
                "fps=15,scale=640:-1:flags=lanczos,split[s0][s1];[s0]palettegen[p];[s1][p]paletteuse".to_string(),
                "-loop".to_string(),
                "0".to_string(),
            ]);
        }
    }

    args.push(output.to_string());
    args
}

/// Parsea una línea de `ffmpeg -progress pipe:1` (`out_time_us=...`) a progreso [0.0, 1.0].
pub fn parse_progress_line(line: &str, total_duration_secs: f64) -> Option<f32> {
    if total_duration_secs <= 0.0 {
        return None;
    }
    let val = line.trim().strip_prefix("out_time_us=")?;
    let us = val.parse::<f64>().ok()?;
    let secs = (us / 1_000_000.0).max(0.0);
    Some((secs / total_duration_secs).clamp(0.0, 1.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitrate::calculate_bitrate_plan;

    #[test]
    fn trim_uses_duration_t_not_to() {
        let args = build_ffmpeg_args(
            "in.mp4",
            "out.mp4",
            10.0,
            20.0,
            ExportMode::LosslessTrim,
            VideoEncoder::X264,
            None,
            ExportOptions::default(),
        );
        let ss_idx = args.iter().position(|a| a == "-ss").unwrap();
        assert_eq!(args[ss_idx + 1], "10.000");

        let t_idx = args.iter().position(|a| a == "-t").unwrap();
        assert_eq!(args[t_idx + 1], "10.000");
        assert!(!args.contains(&"-to".to_string()));
    }

    #[test]
    fn lossless_trim_uses_stream_copy() {
        let args = build_ffmpeg_args(
            "in.mp4",
            "out.mp4",
            5.0,
            25.0,
            ExportMode::LosslessTrim,
            VideoEncoder::X264,
            None,
            ExportOptions::default(),
        );
        assert!(args.contains(&"copy".to_string()));
        assert!(args.contains(&"make_zero".to_string()));
        let t_idx = args.iter().position(|a| a == "-t").unwrap();
        assert_eq!(args[t_idx + 1], "20.000");
    }

    #[test]
    fn discord_compression_sets_target_bitrate_and_nvenc_tuning() {
        let plan = calculate_bitrate_plan(60.0, 9.5, 1080, false).unwrap();
        let args = build_ffmpeg_args(
            "in.mp4",
            "out.mp4",
            0.0,
            60.0,
            ExportMode::Discord10Mb,
            VideoEncoder::Nvenc,
            Some(&plan),
            ExportOptions::default(),
        );
        assert!(args.contains(&"h264_nvenc".to_string()));
        assert!(args.contains(&"p4".to_string()));
        assert!(args.contains(&"yuv420p".to_string()));
        assert!(args.contains(&format!("{}k", plan.video_kbps)));
        assert!(args.contains(&"+faststart".to_string()));
        assert!(!args.contains(&"-an".to_string()));
    }

    #[test]
    fn qsv_uses_veryfast_and_nv12() {
        let plan = calculate_bitrate_plan(30.0, 9.5, 1080, false).unwrap();
        let args = build_ffmpeg_args(
            "in.mp4",
            "out.mp4",
            0.0,
            30.0,
            ExportMode::Discord10Mb,
            VideoEncoder::Qsv,
            Some(&plan),
            ExportOptions::default(),
        );
        assert!(args.contains(&"h264_qsv".to_string()));
        let preset_idx = args.iter().position(|a| a == "-preset").unwrap();
        assert_eq!(args[preset_idx + 1], "veryfast");
        let pix_idx = args.iter().position(|a| a == "-pix_fmt").unwrap();
        assert_eq!(args[pix_idx + 1], "nv12");
    }

    #[test]
    fn amf_and_x264_tuning_flags() {
        let plan = calculate_bitrate_plan(30.0, 9.5, 1080, false).unwrap();
        let amf_args = build_ffmpeg_args(
            "in.mp4",
            "out.mp4",
            0.0,
            30.0,
            ExportMode::Discord10Mb,
            VideoEncoder::Amf,
            Some(&plan),
            ExportOptions::default(),
        );
        let q_idx = amf_args.iter().position(|a| a == "-quality").unwrap();
        assert_eq!(amf_args[q_idx + 1], "balanced");
        let p_idx = amf_args.iter().position(|a| a == "-pix_fmt").unwrap();
        assert_eq!(amf_args[p_idx + 1], "yuv420p");

        let x264_args = build_ffmpeg_args(
            "in.mp4",
            "out.mp4",
            0.0,
            30.0,
            ExportMode::Discord10Mb,
            VideoEncoder::X264,
            Some(&plan),
            ExportOptions::default(),
        );
        let pr_idx = x264_args.iter().position(|a| a == "-preset").unwrap();
        assert_eq!(x264_args[pr_idx + 1], "fast");
        let pf_idx = x264_args.iter().position(|a| a == "-profile:v").unwrap();
        assert_eq!(x264_args[pf_idx + 1], "high");
        let px_idx = x264_args.iter().position(|a| a == "-pix_fmt").unwrap();
        assert_eq!(x264_args[px_idx + 1], "yuv420p");
    }

    #[test]
    fn mute_audio_passes_an_and_omits_audio_codec() {
        let plan = calculate_bitrate_plan(45.0, 9.5, 1080, true).unwrap();
        let args = build_ffmpeg_args(
            "in.mp4",
            "out.mp4",
            2.0,
            47.0,
            ExportMode::Discord10Mb,
            VideoEncoder::Qsv,
            Some(&plan),
            ExportOptions {
                mute_audio: true,
                cap_30fps: false,
            },
        );
        assert!(args.contains(&"-an".to_string()));
        assert!(!args.contains(&"-c:a".to_string()));
        assert!(!args.contains(&"aac".to_string()));
    }

    #[test]
    fn cap_30fps_adds_fps_filter_with_and_without_scale() {
        let short_plan = calculate_bitrate_plan(15.0, 9.5, 1080, false).unwrap();
        let args_no_scale = build_ffmpeg_args(
            "in.mp4",
            "out.mp4",
            0.0,
            15.0,
            ExportMode::Discord10Mb,
            VideoEncoder::X264,
            Some(&short_plan),
            ExportOptions {
                mute_audio: false,
                cap_30fps: true,
            },
        );
        let vf_idx = args_no_scale.iter().position(|a| a == "-vf").unwrap();
        assert_eq!(args_no_scale[vf_idx + 1], "fps=30");

        let long_plan = calculate_bitrate_plan(120.0, 9.5, 1080, false).unwrap();
        let args_with_scale = build_ffmpeg_args(
            "in.mp4",
            "out.mp4",
            0.0,
            120.0,
            ExportMode::Discord10Mb,
            VideoEncoder::X264,
            Some(&long_plan),
            ExportOptions {
                mute_audio: false,
                cap_30fps: true,
            },
        );
        let vf_idx2 = args_with_scale.iter().position(|a| a == "-vf").unwrap();
        assert_eq!(args_with_scale[vf_idx2 + 1], "fps=30,scale=-2:480");
    }

    #[test]
    fn parses_ffmpeg_progress_correctly() {
        assert_eq!(parse_progress_line("out_time_us=5000000", 10.0), Some(0.5));
        assert_eq!(parse_progress_line("out_time_us=15000000", 10.0), Some(1.0));
        assert_eq!(parse_progress_line("out_time_us=0", 10.0), Some(0.0));
        assert_eq!(parse_progress_line("out_time_us=N/A", 10.0), None);
        assert_eq!(parse_progress_line("out_time_us=5000000", 0.0), None);
        assert_eq!(parse_progress_line("bitrate=1200kbits/s", 10.0), None);
    }

    #[test]
    fn detects_hardware_encoders() {
        let sample = " V..... h264_nvenc NVIDIA NVENC\n V..... h264_qsv Intel QSV\n V..... libx264 libx264 H.264";
        let list = detect_encoders_from_text(sample);
        assert_eq!(
            list,
            vec![VideoEncoder::Nvenc, VideoEncoder::Qsv, VideoEncoder::X264]
        );
    }
}
