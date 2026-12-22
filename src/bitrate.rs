#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitratePlan {
    pub total_kbps: u32,
    pub video_kbps: u32,
    pub audio_kbps: u32,
    pub scale_height: Option<u32>,
    pub muted: bool,
}

/// Calcula el bitrate objetivo para que el video recortado quepa dentro de `target_mb`
/// (aplicando margen de seguridad del 4% para cabecera de contenedor MP4/MKV).
/// Cuando `mute_audio` es `true`, asigna el 100% del presupuesto de bitrate al video.
pub fn calculate_bitrate_plan(
    duration_secs: f64,
    target_mb: f64,
    source_height: u32,
    mute_audio: bool,
) -> Result<BitratePlan, String> {
    if duration_secs <= 0.1 {
        return Err("La duración del recorte debe ser mayor a 0.1 segundos.".to_string());
    }
    if target_mb <= 0.2 {
        return Err("El tamaño objetivo debe ser mayor a 0.2 MB.".to_string());
    }

    let safe_bits = target_mb * 0.96 * 8.0 * 1024.0 * 1024.0;
    let total_kbps = (safe_bits / duration_secs / 1000.0).floor().max(120.0) as u32;

    let audio_kbps = if mute_audio {
        0
    } else if total_kbps >= 1500 {
        128
    } else if total_kbps >= 650 {
        96
    } else if total_kbps >= 320 {
        64
    } else {
        48
    };

    let video_kbps = if mute_audio {
        total_kbps.max(80)
    } else {
        total_kbps.saturating_sub(audio_kbps).max(80)
    };

    let desired_height = if video_kbps < 350 {
        360
    } else if video_kbps < 750 {
        480
    } else if video_kbps < 1800 {
        720
    } else {
        source_height
    };

    let scale_height = if source_height > 0 && desired_height > 0 && desired_height < source_height {
        Some(desired_height)
    } else {
        None
    };

    Ok(BitratePlan {
        total_kbps,
        video_kbps,
        audio_kbps,
        scale_height,
        muted: mute_audio,
    })
}

/// Convierte una cadena como "90", "01:30" o "00:01:30.5" a segundos.
pub fn parse_timecode(input: &str) -> Result<f64, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("El tiempo no puede estar vacío.".to_string());
    }

    let parts: Vec<&str> = trimmed.split(':').collect();
    match parts.len() {
        1 => {
            let secs = parts[0]
                .parse::<f64>()
                .map_err(|_| format!("Tiempo inválido: '{}'", input))?;
            if secs < 0.0 || !secs.is_finite() {
                return Err("El tiempo no puede ser negativo.".to_string());
            }
            Ok(secs)
        }
        2 => {
            let mins = parts[0]
                .parse::<f64>()
                .map_err(|_| format!("Minutos inválidos: '{}'", input))?;
            let secs = parts[1]
                .parse::<f64>()
                .map_err(|_| format!("Segundos inválidos: '{}'", input))?;
            if mins < 0.0 || secs < 0.0 || !mins.is_finite() || !secs.is_finite() {
                return Err("El tiempo no puede ser negativo.".to_string());
            }
            Ok(mins * 60.0 + secs)
        }
        3 => {
            let hrs = parts[0]
                .parse::<f64>()
                .map_err(|_| format!("Horas inválidas: '{}'", input))?;
            let mins = parts[1]
                .parse::<f64>()
                .map_err(|_| format!("Minutos inválidos: '{}'", input))?;
            let secs = parts[2]
                .parse::<f64>()
                .map_err(|_| format!("Segundos inválidos: '{}'", input))?;
            if hrs < 0.0 || mins < 0.0 || secs < 0.0 || !hrs.is_finite() || !mins.is_finite() || !secs.is_finite() {
                return Err("El tiempo no puede ser negativo.".to_string());
            }
            Ok(hrs * 3600.0 + mins * 60.0 + secs)
        }
        _ => Err(format!("Formato de tiempo no soportado: '{}'", input)),
    }
}

pub fn format_timecode(seconds: f64) -> String {
    let clamped = seconds.max(0.0);
    let total_secs = clamped.floor() as u64;
    let hrs = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    format!("{:02}:{:02}:{:02}", hrs, mins, secs)
}

pub fn format_timecode_short(seconds: f64) -> String {
    let clamped = seconds.max(0.0);
    let total_secs = clamped.floor() as u64;
    let hrs = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    if hrs > 0 {
        format!("{}:{:02}:{:02}", hrs, mins, secs)
    } else {
        format!("{:02}:{:02}", mins, secs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discord_10mb_short_clip_keeps_high_quality() {
        let plan = calculate_bitrate_plan(20.0, 9.5, 1080, false).unwrap();
        assert!(plan.video_kbps > 3000);
        assert_eq!(plan.audio_kbps, 128);
        assert_eq!(plan.scale_height, None);
        assert!(!plan.muted);
    }

    #[test]
    fn discord_10mb_long_clip_downscales() {
        let plan = calculate_bitrate_plan(120.0, 9.5, 1080, false).unwrap();
        assert!(plan.video_kbps < 750);
        assert_eq!(plan.scale_height, Some(480));
        assert!(!plan.muted);
    }

    #[test]
    fn mute_audio_gives_100_percent_bitrate_to_video() {
        let with_audio = calculate_bitrate_plan(40.0, 9.5, 1080, false).unwrap();
        let muted = calculate_bitrate_plan(40.0, 9.5, 1080, true).unwrap();
        assert_eq!(muted.audio_kbps, 0);
        assert_eq!(muted.video_kbps, muted.total_kbps);
        assert!(muted.muted);
        assert_eq!(muted.total_kbps, with_audio.total_kbps);
        assert!(muted.video_kbps > with_audio.video_kbps);
    }

    #[test]
    fn timecode_parsing_and_formatting() {
        assert_eq!(parse_timecode("45").unwrap(), 45.0);
        assert_eq!(parse_timecode("01:30").unwrap(), 90.0);
        assert_eq!(parse_timecode("01:02:03.5").unwrap(), 3723.5);
        assert_eq!(format_timecode(3723.9), "01:02:03");
        assert_eq!(format_timecode_short(95.0), "01:35");
        assert_eq!(format_timecode_short(3723.0), "1:02:03");
        assert!(parse_timecode("1:2:3:4").is_err());
        assert!(parse_timecode("-5").is_err());
    }
}
