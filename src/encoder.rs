use std::path::{Path, PathBuf};
use std::process::Command;

use crate::bitrate::BitratePlan;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoEncoder {
    Nvenc,
    Amf,
    Qsv,
    X264,
}

impl VideoEncoder {
    pub fn codec_name(self) -> &'static str {
        match self {
            VideoEncoder::Nvenc => "h264_nvenc",
            VideoEncoder::Amf => "h264_amf",
            VideoEncoder::Qsv => "h264_qsv",
            VideoEncoder::X264 => "libx264",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            VideoEncoder::Nvenc => "NVIDIA NVENC (h264_nvenc)",
            VideoEncoder::Amf => "AMD AMF (h264_amf)",
            VideoEncoder::Qsv => "Intel QSV (h264_qsv)",
            VideoEncoder::X264 => "CPU x264 (libx264)",
        }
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
            ExportMode::LosslessTrim => "Recorte sin pérdida (Lossless)",
            ExportMode::Discord10Mb => "Comprimir Discord (<10 MB)",
            ExportMode::WhatsApp25Mb => "Comprimir WhatsApp/Correo (<25 MB)",
            ExportMode::CustomMb => "Tamaño personalizado (MB)",
            ExportMode::AudioMp3 => "Solo audio (MP3)",
            ExportMode::AudioOpus => "Solo audio (Opus)",
            ExportMode::Gif => "Convertir a GIF optimizado",
        }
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

pub fn detect_encoders() -> Vec<VideoEncoder> {
    let output = Command::new("ffmpeg")
        .args(["-hide_banner", "-encoders"])
        .output();

    let Ok(out) = output else {
        return vec![VideoEncoder::X264];
    };

    let stdout = String::from_utf8_lossy(&out.stdout);
    detect_encoders_from_text(&stdout)
}

pub fn detect_encoders_from_text(text: &str) -> Vec<VideoEncoder> {
    let mut found = Vec::new();
    for (needle, enc) in [
        ("h264_nvenc", VideoEncoder::Nvenc),
        ("h264_amf", VideoEncoder::Amf),
        ("h264_qsv", VideoEncoder::Qsv),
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
) -> Vec<String> {
    let mut args = vec![
        "-y".to_string(),
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-progress".to_string(),
        "pipe:1".to_string(),
        "-ss".to_string(),
        format!("{:.3}", start_secs.max(0.0)),
    ];

    if end_secs > start_secs {
        args.push("-to".to_string());
        args.push(format!("{:.3}", end_secs));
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
        }
        ExportMode::Discord10Mb | ExportMode::WhatsApp25Mb | ExportMode::CustomMb => {
            let p = plan.expect("BitratePlan requerido para modo compresión");
            args.extend(["-c:v".to_string(), encoder.codec_name().to_string()]);
            match encoder {
                VideoEncoder::Nvenc => args.extend(["-preset".to_string(), "p4".to_string()]),
                VideoEncoder::X264 => args.extend(["-preset".to_string(), "fast".to_string()]),
                VideoEncoder::Amf | VideoEncoder::Qsv => {}
            }
            args.extend([
                "-b:v".to_string(),
                format!("{}k", p.video_kbps),
                "-maxrate".to_string(),
                format!("{}k", p.video_kbps),
                "-bufsize".to_string(),
                format!("{}k", p.video_kbps * 2),
                "-pix_fmt".to_string(),
                "yuv420p".to_string(),
                "-c:a".to_string(),
                "aac".to_string(),
                "-b:a".to_string(),
                format!("{}k", p.audio_kbps),
                "-movflags".to_string(),
                "+faststart".to_string(),
            ]);
            if let Some(h) = p.scale_height {
                args.extend(["-vf".to_string(), format!("scale=-2:{}", h)]);
            }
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
    let secs = us / 1_000_000.0;
    Some((secs / total_duration_secs).clamp(0.0, 1.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitrate::calculate_bitrate_plan;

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
        );
        assert!(args.contains(&"copy".to_string()));
        assert!(args.contains(&"make_zero".to_string()));
    }

    #[test]
    fn discord_compression_sets_target_bitrate_and_encoder() {
        let plan = calculate_bitrate_plan(60.0, 9.5, 1080).unwrap();
        let args = build_ffmpeg_args(
            "in.mp4",
            "out.mp4",
            0.0,
            60.0,
            ExportMode::Discord10Mb,
            VideoEncoder::Nvenc,
            Some(&plan),
        );
        assert!(args.contains(&"h264_nvenc".to_string()));
        assert!(args.contains(&format!("{}k", plan.video_kbps)));
        assert!(args.contains(&"+faststart".to_string()));
    }

    #[test]
    fn parses_ffmpeg_progress_correctly() {
        assert_eq!(parse_progress_line("out_time_us=5000000", 10.0), Some(0.5));
        assert_eq!(parse_progress_line("out_time_us=15000000", 10.0), Some(1.0));
        assert_eq!(parse_progress_line("bitrate=1200kbits/s", 10.0), None);
    }

    #[test]
    fn detects_hardware_encoders() {
        let sample = " V..... h264_nvenc NVIDIA NVENC\n V..... libx264 libx264 H.264";
        let list = detect_encoders_from_text(sample);
        assert_eq!(list, vec![VideoEncoder::Nvenc, VideoEncoder::X264]);
    }
}
