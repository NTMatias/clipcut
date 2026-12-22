use serde::Deserialize;
use std::path::Path;
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
use crate::encoder::CREATE_NO_WINDOW;

#[derive(Debug, Clone, Default)]
pub struct MediaInfo {
    pub path: String,
    pub duration_secs: f64,
    pub size_bytes: u64,
    pub width: u32,
    pub height: u32,
    pub video_codec: String,
    pub audio_codec: String,
    pub bitrate_kbps: u64,
}

#[derive(Debug, Deserialize)]
struct FfprobeOutput {
    format: Option<FfprobeFormat>,
    streams: Option<Vec<FfprobeStream>>,
}

#[derive(Debug, Deserialize)]
struct FfprobeFormat {
    duration: Option<String>,
    size: Option<String>,
    bit_rate: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FfprobeStream {
    codec_type: Option<String>,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
}

pub fn check_ffmpeg_available() -> bool {
    let mut ff = Command::new("ffmpeg");
    ff.arg("-version");
    #[cfg(windows)]
    ff.creation_flags(CREATE_NO_WINDOW);
    let ffmpeg_ok = ff.output().map(|o| o.status.success()).unwrap_or(false);

    let mut fp = Command::new("ffprobe");
    fp.arg("-version");
    #[cfg(windows)]
    fp.creation_flags(CREATE_NO_WINDOW);
    let ffprobe_ok = fp.output().map(|o| o.status.success()).unwrap_or(false);

    ffmpeg_ok && ffprobe_ok
}

pub fn probe_media(path: &Path) -> Result<MediaInfo, String> {
    let path_str = path.to_string_lossy().to_string();
    let mut cmd = Command::new("ffprobe");
    cmd.args([
        "-v",
        "quiet",
        "-print_format",
        "json",
        "-show_format",
        "-show_streams",
        &path_str,
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd
        .output()
        .map_err(|e| format!("No se pudo ejecutar ffprobe: {}", e))?;

    if !output.status.success() {
        return Err("ffprobe devolvió un error al analizar el archivo.".to_string());
    }

    let parsed: FfprobeOutput = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Error leyendo JSON de ffprobe: {}", e))?;

    let mut info = MediaInfo {
        path: path_str,
        ..Default::default()
    };

    if let Some(fmt) = parsed.format {
        info.duration_secs = fmt
            .duration
            .as_deref()
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(0.0);
        info.size_bytes = fmt
            .size
            .as_deref()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        info.bitrate_kbps = fmt
            .bit_rate
            .as_deref()
            .and_then(|s| s.parse::<u64>().ok())
            .map(|b| b / 1000)
            .unwrap_or(0);
    }

    if let Some(streams) = parsed.streams {
        for s in streams {
            match s.codec_type.as_deref() {
                Some("video") if info.video_codec.is_empty() => {
                    info.video_codec = s.codec_name.unwrap_or_default();
                    info.width = s.width.unwrap_or(0);
                    info.height = s.height.unwrap_or(0);
                }
                Some("audio") if info.audio_codec.is_empty() => {
                    info.audio_codec = s.codec_name.unwrap_or_default();
                }
                _ => {}
            }
        }
    }

    Ok(info)
}

/// Extrae un fotograma PNG real en `secs` (escalado a 640px de ancho) mediante pipe.
pub async fn extract_preview_frame(path: String, secs: f64) -> Result<Vec<u8>, String> {
    let clamped = secs.max(0.0);
    let mut cmd = tokio::process::Command::new("ffmpeg");
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-ss",
        &format!("{:.3}", clamped),
        "-i",
        &path,
        "-frames:v",
        "1",
        "-vf",
        "scale=640:-2",
        "-f",
        "image2pipe",
        "-vcodec",
        "png",
        "-",
    ])
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd
        .output()
        .await
        .map_err(|e| format!("No se pudo extraer fotograma: {}", e))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let msg = if err.trim().is_empty() {
            "FFmpeg no devolvió ningún fotograma.".to_string()
        } else {
            err.trim().to_string()
        };
        return Err(msg);
    }

    if output.stdout.is_empty() {
        return Err("El fotograma extraído está vacío.".to_string());
    }

    Ok(output.stdout)
}
