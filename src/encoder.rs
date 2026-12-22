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
            VideoEncoder::Nvenc => "NVIDIA NVENC",
            VideoEncoder::Qsv => "Intel QSV",
            VideoEncoder::Amf => "AMD AMF",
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
            ExportMode::LosslessTrim => "Sin pérdida",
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
            ExportMode::LosslessTrim => "Copia directa · Instantáneo",
            ExportMode::Discord10Mb => "9.5 MB · Listo para chat",
            ExportMode::WhatsApp25Mb => "24 MB · Correo / WA",
            ExportMode::CustomMb => "Límite exacto en MB",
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

    pub fn is_audio_only(self) -> bool {
        matches!(self, ExportMode::AudioMp3 | ExportMode::AudioOpus)
    }

    pub fn supports_reencode_transforms(self) -> bool {
        !matches!(self, ExportMode::LosslessTrim)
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
pub enum AspectCrop {
    #[default]
    Original,
    Vertical9x16,
    Square1x1,
}

impl AspectCrop {
    pub fn all() -> &'static [AspectCrop] {
        &[
            AspectCrop::Original,
            AspectCrop::Vertical9x16,
            AspectCrop::Square1x1,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            AspectCrop::Original => "Original",
            AspectCrop::Vertical9x16 => "9:16",
            AspectCrop::Square1x1 => "1:1",
        }
    }

    pub fn crop_filter(self) -> Option<&'static str> {
        match self {
            AspectCrop::Original => None,
            AspectCrop::Vertical9x16 => Some("crop=ih*9/16:ih:(iw-ih*9/16)/2:0"),
            AspectCrop::Square1x1 => {
                Some("crop=min(iw\\,ih):min(iw\\,ih):(iw-min(iw\\,ih))/2:(ih-min(iw\\,ih))/2")
            }
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SpeedPreset {
    Half05x,
    #[default]
    Normal1x,
    Fast15x,
    Double2x,
}

impl SpeedPreset {
    pub fn all() -> &'static [SpeedPreset] {
        &[
            SpeedPreset::Half05x,
            SpeedPreset::Normal1x,
            SpeedPreset::Fast15x,
            SpeedPreset::Double2x,
        ]
    }

    pub fn factor(self) -> f64 {
        match self {
            SpeedPreset::Half05x => 0.5,
            SpeedPreset::Normal1x => 1.0,
            SpeedPreset::Fast15x => 1.5,
            SpeedPreset::Double2x => 2.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SpeedPreset::Half05x => "0.5×",
            SpeedPreset::Normal1x => "1×",
            SpeedPreset::Fast15x => "1.5×",
            SpeedPreset::Double2x => "2×",
        }
    }

    pub fn video_filter(self) -> Option<String> {
        if self == SpeedPreset::Normal1x {
            None
        } else {
            Some(format!("setpts={:.4}*PTS", 1.0 / self.factor()))
        }
    }

    pub fn audio_filter(self) -> Option<String> {
        if self == SpeedPreset::Normal1x {
            None
        } else {
            Some(format!("atempo={:.2}", self.factor()))
        }
    }

    pub fn effective_duration(self, clip_duration: f64) -> f64 {
        (clip_duration / self.factor()).max(0.0)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum VolumeLevel {
    V50,
    #[default]
    V100,
    V150,
    V200,
}

impl VolumeLevel {
    pub fn all() -> &'static [VolumeLevel] {
        &[
            VolumeLevel::V50,
            VolumeLevel::V100,
            VolumeLevel::V150,
            VolumeLevel::V200,
        ]
    }

    pub fn factor(self) -> f64 {
        match self {
            VolumeLevel::V50 => 0.5,
            VolumeLevel::V100 => 1.0,
            VolumeLevel::V150 => 1.5,
            VolumeLevel::V200 => 2.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            VolumeLevel::V50 => "50%",
            VolumeLevel::V100 => "100%",
            VolumeLevel::V150 => "150%",
            VolumeLevel::V200 => "200%",
        }
    }

    pub fn audio_filter(self) -> Option<String> {
        if self == VolumeLevel::V100 {
            None
        } else {
            Some(format!("volume={:.2}", self.factor()))
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExportOptions {
    pub mute_audio: bool,
    pub cap_30fps: bool,
    pub crop: AspectCrop,
    pub speed: SpeedPreset,
    pub volume: VolumeLevel,
}

fn build_audio_filters(options: ExportOptions) -> Option<String> {
    if options.mute_audio {
        return None;
    }
    let mut filters = Vec::new();
    if let Some(af) = options.speed.audio_filter() {
        filters.push(af);
    }
    if let Some(vf) = options.volume.audio_filter() {
        filters.push(vf);
    }
    if filters.is_empty() {
        None
    } else {
        Some(filters.join(","))
    }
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
                if let Some(af) = build_audio_filters(options) {
                    args.extend(["-af".to_string(), af]);
                }
                args.extend([
                    "-c:a".to_string(),
                    "aac".to_string(),
                    "-b:a".to_string(),
                    format!("{}k", p.audio_kbps),
                ]);
            }

            let mut filters = Vec::new();
            if let Some(speed_vf) = options.speed.video_filter() {
                filters.push(speed_vf);
            }
            if let Some(crop_vf) = options.crop.crop_filter() {
                filters.push(crop_vf.to_string());
            }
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
            args.push("-vn".to_string());
            if let Some(af) = build_audio_filters(options) {
                args.extend(["-af".to_string(), af]);
            }
            args.extend([
                "-c:a".to_string(),
                "libmp3lame".to_string(),
                "-b:a".to_string(),
                "192k".to_string(),
            ]);
        }
        ExportMode::AudioOpus => {
            args.push("-vn".to_string());
            if let Some(af) = build_audio_filters(options) {
                args.extend(["-af".to_string(), af]);
            }
            args.extend([
                "-c:a".to_string(),
                "libopus".to_string(),
                "-b:a".to_string(),
                "96k".to_string(),
            ]);
        }
        ExportMode::Gif => {
            let mut prefix = Vec::new();
            if let Some(speed_vf) = options.speed.video_filter() {
                prefix.push(speed_vf);
            }
            if let Some(crop_vf) = options.crop.crop_filter() {
                prefix.push(crop_vf.to_string());
            }
            prefix.push("fps=15".to_string());
            prefix.push("scale=640:-1:flags=lanczos".to_string());
            let vf = format!(
                "{},split[s0][s1];[s0]palettegen[p];[s1][p]paletteuse",
                prefix.join(",")
            );
            args.extend(["-vf".to_string(), vf, "-loop".to_string(), "0".to_string()]);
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
        assert!(!args.contains(&"-vf".to_string()));
        assert!(!args.contains(&"-af".to_string()));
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
                volume: VolumeLevel::V150,
                speed: SpeedPreset::Double2x,
                ..ExportOptions::default()
            },
        );
        assert!(args.contains(&"-an".to_string()));
        assert!(!args.contains(&"-c:a".to_string()));
        assert!(!args.contains(&"-af".to_string()));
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
                cap_30fps: true,
                ..ExportOptions::default()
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
                cap_30fps: true,
                ..ExportOptions::default()
            },
        );
        let vf_idx2 = args_with_scale.iter().position(|a| a == "-vf").unwrap();
        assert_eq!(args_with_scale[vf_idx2 + 1], "fps=30,scale=-2:480");
    }

    #[test]
    fn aspect_crop_vertical_9x16_applies_to_compressed_and_gif() {
        let plan = calculate_bitrate_plan(20.0, 9.5, 1080, false).unwrap();
        let opts = ExportOptions {
            crop: AspectCrop::Vertical9x16,
            ..ExportOptions::default()
        };
        let args = build_ffmpeg_args(
            "in.mp4",
            "out.mp4",
            0.0,
            20.0,
            ExportMode::Discord10Mb,
            VideoEncoder::Qsv,
            Some(&plan),
            opts,
        );
        let vf_idx = args.iter().position(|a| a == "-vf").unwrap();
        assert_eq!(args[vf_idx + 1], "crop=ih*9/16:ih:(iw-ih*9/16)/2:0");

        let gif_args = build_ffmpeg_args(
            "in.mp4",
            "out.gif",
            0.0,
            10.0,
            ExportMode::Gif,
            VideoEncoder::X264,
            None,
            opts,
        );
        let gvf_idx = gif_args.iter().position(|a| a == "-vf").unwrap();
        assert!(gif_args[gvf_idx + 1].starts_with("crop=ih*9/16:ih:(iw-ih*9/16)/2:0,fps=15,"));
    }

    #[test]
    fn aspect_crop_square_1x1_applies_exact_filter() {
        let plan = calculate_bitrate_plan(20.0, 9.5, 1080, false).unwrap();
        let args = build_ffmpeg_args(
            "in.mp4",
            "out.mp4",
            0.0,
            20.0,
            ExportMode::CustomMb,
            VideoEncoder::X264,
            Some(&plan),
            ExportOptions {
                crop: AspectCrop::Square1x1,
                ..ExportOptions::default()
            },
        );
        let vf_idx = args.iter().position(|a| a == "-vf").unwrap();
        assert_eq!(
            args[vf_idx + 1],
            "crop=min(iw\\,ih):min(iw\\,ih):(iw-min(iw\\,ih))/2:(ih-min(iw\\,ih))/2"
        );
    }

    #[test]
    fn speed_double_2x_sets_setpts_atempo_and_effective_duration() {
        let speed = SpeedPreset::Double2x;
        assert_eq!(speed.effective_duration(60.0), 30.0);

        let effective = speed.effective_duration(60.0);
        let plan = calculate_bitrate_plan(effective, 9.5, 1080, false).unwrap();
        let args = build_ffmpeg_args(
            "in.mp4",
            "out.mp4",
            0.0,
            60.0,
            ExportMode::Discord10Mb,
            VideoEncoder::Qsv,
            Some(&plan),
            ExportOptions {
                speed,
                ..ExportOptions::default()
            },
        );
        let vf_idx = args.iter().position(|a| a == "-vf").unwrap();
        assert!(args[vf_idx + 1].contains("setpts=0.5000*PTS"));

        let af_idx = args.iter().position(|a| a == "-af").unwrap();
        assert_eq!(args[af_idx + 1], "atempo=2.00");

        let full_plan = calculate_bitrate_plan(60.0, 9.5, 1080, false).unwrap();
        assert!(plan.video_kbps > full_plan.video_kbps);
    }

    #[test]
    fn volume_150_applies_to_video_and_audio_only_modes() {
        let plan = calculate_bitrate_plan(20.0, 9.5, 1080, false).unwrap();
        let opts = ExportOptions {
            volume: VolumeLevel::V150,
            ..ExportOptions::default()
        };

        let video_args = build_ffmpeg_args(
            "in.mp4",
            "out.mp4",
            0.0,
            20.0,
            ExportMode::Discord10Mb,
            VideoEncoder::X264,
            Some(&plan),
            opts,
        );
        let v_af = video_args.iter().position(|a| a == "-af").unwrap();
        assert_eq!(video_args[v_af + 1], "volume=1.50");

        let mp3_args = build_ffmpeg_args(
            "in.mp4",
            "out.mp3",
            0.0,
            20.0,
            ExportMode::AudioMp3,
            VideoEncoder::X264,
            None,
            opts,
        );
        let m_af = mp3_args.iter().position(|a| a == "-af").unwrap();
        assert_eq!(mp3_args[m_af + 1], "volume=1.50");

        let opus_args = build_ffmpeg_args(
            "in.mp4",
            "out.opus",
            0.0,
            20.0,
            ExportMode::AudioOpus,
            VideoEncoder::X264,
            None,
            ExportOptions {
                speed: SpeedPreset::Double2x,
                volume: VolumeLevel::V150,
                ..ExportOptions::default()
            },
        );
        let o_af = opus_args.iter().position(|a| a == "-af").unwrap();
        assert_eq!(opus_args[o_af + 1], "atempo=2.00,volume=1.50");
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
