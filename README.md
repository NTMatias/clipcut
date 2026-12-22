# ClipCut

Recortador de video **sin pérdida (lossless)** y compresor inteligente a **tamaño objetivo (Discord 10 MB / WhatsApp 25 MB / Personalizado)** escrito en Rust nativo con [Iced](https://github.com/iced-rs/iced).

## Características del MVP

- **Recorte sin pérdida (Lossless Trim):** Corta videos en segundos usando `-c copy` sin re-codificar CPU.
- **Presets por tamaño objetivo:**
  - `Discord 10 MB` (apunta a `9.5 MB` para margen seguro de contenedor).
  - `WhatsApp / Correo 25 MB` (apunta a `24.0 MB`).
  - `Personalizado (MB)`.
- **Cálculo inteligente de bitrate y resolución:** Ajusta automáticamente `video_kbps`, `audio_kbps` y la escala sugerida (`Original`, `720p`, `480p`, `360p`) según la duración del clip.
- **Aceleración por hardware automática:** Detecta `h264_nvenc` (NVIDIA), `h264_amf` (AMD), `h264_qsv` (Intel) y usa `libx264` como fallback.
- **Extracción de audio** (`MP3` / `Opus`) y **conversión a GIF** con paleta optimizada.
- **Soporte de arrastrar y soltar (Drag & Drop)** y progreso real vía `-progress pipe:1`.

## Requisito externo

ClipCut requiere `ffmpeg` y `ffprobe` en el `PATH` del sistema:

```powershell
winget install Gyan.FFmpeg
```

## Arquitectura

- `src/probe.rs`: Inspección de metadatos de video con `ffprobe` y detección de `ffmpeg`.
- `src/bitrate.rs`: Cálculo de bitrate objetivo, resolución sugerida y parseo/formato de timecodes (`HH:MM:SS`).
- `src/encoder.rs`: Detección de encoders hardware, generación de argumentos `ffmpeg` y seguimiento de progreso.
- `src/main.rs`: Interfaz gráfica nativa oscura en `iced 0.13`.

## Compilación y ejecución (Windows)

```powershell
cargo test
cargo build --release
.\target\release\clipcut.exe
```

## Licencia

MIT
