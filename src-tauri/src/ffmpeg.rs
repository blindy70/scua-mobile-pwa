use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Serialize, Deserialize)]
pub struct ClipExport {
    pub input_path: String,
    pub output_path: String,
    pub start_time: f64,
    pub end_time: f64,
    pub label: String,
}

fn ffmpeg_path(name: &str, resource_dir: &Path) -> PathBuf {
    let bundled = resource_dir.join("ffmpeg-bin").join(name);
    if bundled.exists() {
        bundled
    } else {
        PathBuf::from(name)
    }
}

pub fn probe_video(path: &str, resource_dir: &Path) -> Result<String, String> {
    let ffprobe = ffmpeg_path("ffprobe.exe", resource_dir);
    if !ffprobe.exists() {
        let ffprobe = ffmpeg_path("ffprobe", resource_dir);
        if !ffprobe.exists() {
            return Err("FFprobe not found. Please ensure FFmpeg is installed or bundled.".into());
        }
    }
    let output = Command::new(ffprobe)
        .args(["-v", "quiet", "-print_format", "json", "-show_format", "-show_streams", path])
        .output()
        .map_err(|e| format!("FFprobe not found: {}", e))?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}

fn find_ffmpeg(resource_dir: &Path) -> Result<PathBuf, String> {
    let ffmpeg = ffmpeg_path("ffmpeg.exe", resource_dir);
    if ffmpeg.exists() {
        return Ok(ffmpeg);
    }
    let ffmpeg = ffmpeg_path("ffmpeg", resource_dir);
    if ffmpeg.exists() {
        return Ok(ffmpeg);
    }
    Err("FFmpeg not found. Please ensure FFmpeg is installed or bundled.".into())
}

/// Comprueba si el video de entrada tiene alguna pista de audio. Es necesario
/// porque algunos contenedores (p. ej. AV1/DASH producidos por Google) no
/// incluyen audio; en ese caso referenciar `[0:a]` en el filtergraph hace
/// fallar a ffmpeg con "Stream specifier ':a' ... matches no streams".
///
/// Si no se puede determinar (ffprobe ausente o error), se asume que SÍ hay
/// audio para conservar el comportamiento previo y no silenciar videos.
fn video_has_audio(video_path: &str, resource_dir: &Path) -> bool {
    let ffprobe = ffmpeg_path("ffprobe.exe", resource_dir);
    let ffprobe = if ffprobe.exists() {
        ffprobe
    } else {
        let alt = ffmpeg_path("ffprobe", resource_dir);
        if alt.exists() {
            alt
        } else {
            return true;
        }
    };

    match Command::new(ffprobe)
        .args([
            "-v", "quiet",
            "-select_streams", "a",
            "-show_entries", "stream=index",
            "-of", "csv=p=0",
            video_path,
        ])
        .output()
    {
        Ok(out) => out.status.success() && !String::from_utf8_lossy(&out.stdout).trim().is_empty(),
        Err(_) => true,
    }
}

pub fn cut_clip(clip: &ClipExport, resource_dir: &Path) -> Result<String, String> {
    let ffmpeg = find_ffmpeg(resource_dir)?;
    let output_dir = Path::new(&clip.output_path).parent().unwrap();
    std::fs::create_dir_all(output_dir).map_err(|e| format!("Failed to create output dir: {}", e))?;

    // Two-step seek for frame-accurate cuts (avoids keyframe pre-roll from `-ss`+copy).
    let preseek = (clip.start_time - 10.0).max(0.0);
    let inner_seek = (clip.start_time - preseek).max(0.0);
    let duration = (clip.end_time - clip.start_time).max(0.0);
    let preseek_str = format!("{:.3}", preseek);
    let inner_str = format!("{:.3}", inner_seek);
    let duration_str = format!("{:.3}", duration);

    let output = Command::new(ffmpeg)
        .args([
            "-y",
            "-ss", &preseek_str,
            "-i", &clip.input_path,
            "-ss", &inner_str,
            "-t", &duration_str,
            "-map", "0:v:0?",
            "-map", "0:a?",
            "-c:v", "libx264",
            "-preset", "veryfast",
            "-crf", "23",
            "-c:a", "aac",
            "-b:a", "128k",
            "-avoid_negative_ts", "make_zero",
            "-movflags", "+faststart",
            &clip.output_path,
        ])
        .output()
        .map_err(|e| format!("FFmpeg execution failed: {}", e))?;

    if output.status.success() {
        Ok(format!("Exported: {}", clip.output_path))
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}

pub fn cut_clips_batch(clips: &[ClipExport], resource_dir: &Path) -> Result<Vec<String>, String> {
    let mut results = Vec::new();
    for clip in clips {
        match cut_clip(clip, resource_dir) {
            Ok(msg) => results.push(msg),
            Err(e) => results.push(format!("Error: {} - {}", clip.label, e)),
        }
    }
    Ok(results)
}

pub fn merge_clips_batch(clips: &[ClipExport], output_path: &str, resource_dir: &Path) -> Result<String, String> {
    if clips.is_empty() {
        return Err("No hay clips para unir".into());
    }
    let ffmpeg = find_ffmpeg(resource_dir)?;
    let output_dir = Path::new(output_path).parent().unwrap();
    std::fs::create_dir_all(output_dir).map_err(|e| format!("Failed to create output dir: {}", e))?;

    let temp_dir = std::env::temp_dir().join(format!("scua-merge-{}-{}", std::process::id(), chrono_now_ms()));
    std::fs::create_dir_all(&temp_dir).map_err(|e| format!("Failed to create temp dir: {}", e))?;

    let mut list_file = String::new();
    for (i, clip) in clips.iter().enumerate() {
        let part_path = temp_dir.join(format!("part{}.mp4", i));
        let preseek = (clip.start_time - 10.0).max(0.0);
        let inner_seek = (clip.start_time - preseek).max(0.0);
        let duration = (clip.end_time - clip.start_time).max(0.0);
        let preseek_str = format!("{:.3}", preseek);
        let inner_str = format!("{:.3}", inner_seek);
        let duration_str = format!("{:.3}", duration);
        let status = Command::new(&ffmpeg)
            .args([
                "-y",
                "-ss", &preseek_str,
                "-i", &clip.input_path,
                "-ss", &inner_str,
                "-t", &duration_str,
                "-map", "0:v:0?",
                "-map", "0:a?",
                "-c:v", "libx264",
                "-preset", "veryfast",
                "-crf", "23",
                "-c:a", "aac",
                "-b:a", "128k",
                "-avoid_negative_ts", "make_zero",
                part_path.to_str().unwrap(),
            ])
            .output()
            .map_err(|e| format!("FFmpeg execution failed: {}", e))?;
        if !status.status.success() {
            let err = String::from_utf8_lossy(&status.stderr).to_string();
            let _ = std::fs::remove_dir_all(&temp_dir);
            return Err(format!("Error al cortar el segmento {}: {}", i + 1, err));
        }
        let path_str = part_path.to_string_lossy().replace('\\', "/");
        list_file.push_str(&format!("file '{}'\n", path_str));
    }

    let list_path = temp_dir.join("list.txt");
    std::fs::write(&list_path, &list_file).map_err(|e| format!("Failed to write concat list: {}", e))?;

    let result = Command::new(&ffmpeg)
        .args([
            "-y",
            "-f", "concat",
            "-safe", "0",
            "-i", list_path.to_str().unwrap(),
            "-c", "copy",
            output_path,
        ])
        .output()
        .map_err(|e| format!("FFmpeg execution failed: {}", e))?;

    let _ = std::fs::remove_dir_all(&temp_dir);

    if result.status.success() {
        Ok(format!("Exported (merged): {}", output_path))
    } else {
        Err(String::from_utf8_lossy(&result.stderr).to_string())
    }
}

fn chrono_now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OverlaySegment {
    pub overlay_path: String,
    pub start_time: f64,
    pub end_time: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FreezeSegment {
    pub overlay_path: String,
    pub start_time: f64,
    pub freeze_duration: f64,
}

/// Exporta el video congelando la imagen en cada frame con dibujos dentro del
/// rango del evento [export_start_time, export_end_time] (timestamps absolutos
/// del video fuente). Cada congelado muestra el overlay PNG durante
/// `freeze_duration` segundos (el audio se silencia mientras dura el congelado)
/// y luego reanuda la reproducción normal hasta el siguiente frame dibujado o
/// hasta el final del evento.
pub fn export_video_freeze(
    video_path: &str,
    overlays: &[FreezeSegment],
    export_start_time: f64,
    export_end_time: f64,
    output_path: &str,
    resource_dir: &Path,
    output_width: i32,
    output_height: i32,
) -> Result<String, String> {
    if export_end_time <= export_start_time {
        return Err("Rango de evento no válido para exportar".into());
    }
    let ffmpeg = find_ffmpeg(resource_dir)?;
    let output_dir = Path::new(output_path).parent().unwrap().to_path_buf();
    std::fs::create_dir_all(&output_dir).map_err(|e| format!("Failed to create output dir: {}", e))?;

    // Conserva solo los congelados dentro del rango del evento y los ordena.
    let mut freeze: Vec<FreezeSegment> = overlays
        .iter()
        .filter(|s| s.start_time >= export_start_time && s.start_time < export_end_time)
        .map(|s| FreezeSegment {
            overlay_path: s.overlay_path.clone(),
            start_time: s.start_time,
            freeze_duration: s.freeze_duration.max(0.5),
        })
        .collect();
    if freeze.is_empty() {
        return Err("No hay congelados dentro del evento para exportar".into());
    }
    freeze.sort_by(|a, b| a.start_time.total_cmp(&b.start_time));

    // Construye la lista de comandos.
    let mut cmd = Command::new(&ffmpeg);
    cmd.arg("-y").arg("-i").arg(video_path);

    let mut filter = String::new();
    let mut seg_idx = 0usize;
    // Input 0 es el video; cada overlay PNG ocupa el siguiente input.
    let mut ov_input = 1usize;

    // El video fuente se recorre desde el inicio del evento. Cada congelado
    // "inserta" su duración extra en la línea de tiempo de salida.
    let mut src_cursor = export_start_time;

    // El audio se elimina por completo: la exportación con dibujos es solo
    // vídeo (los congelados rompen la continuidad del audio original).
    //
    // Emite un segmento de reproducción normal [src_cursor, end] si tiene
    // duración positiva.
    macro_rules! play_segment {
        ($end:expr) => {
            let end = $end;
            if end > src_cursor {
                let play_s = src_cursor;
                let play_e = end;
                filter.push_str(&format!(
                    "[0:v]trim=start={:.3}:end={:.3},setpts=PTS-STARTPTS,scale={}:{}:flags=bilinear,setsar=1[v{}];",
                    play_s, play_e, output_width, output_height, seg_idx,
                ));
                seg_idx += 1;
            }
        };
    }

    // Emite un segmento de congelado del overlay PNG.
    macro_rules! freeze_segment {
        ($seg:expr) => {{
            let s = $seg;
            cmd.arg("-loop").arg("1").arg("-framerate").arg("30")
               .arg("-t").arg(format!("{:.3}", s.freeze_duration))
               .arg("-i").arg(&s.overlay_path);
            filter.push_str(&format!(
                "[{}:v:0]scale={}:{}:flags=bilinear,setsar=1,format=yuv420p[v{}];",
                ov_input, output_width, output_height, seg_idx,
            ));
            seg_idx += 1;
            ov_input += 1;
        }};
    }

    // Segmento de reproducción desde el inicio del evento hasta el primer
    // frame dibujado.
    play_segment!(freeze[0].start_time);

    for (i, seg) in freeze.iter().enumerate() {
        freeze_segment!(seg);
        src_cursor = seg.start_time;

        // Reproducción normal hasta el siguiente frame dibujado, o hasta el
        // final del evento si es el último congelado.
        if i == freeze.len() - 1 {
            play_segment!(export_end_time);
        } else {
            play_segment!(freeze[i + 1].start_time);
        }
    }

    // Concatena todos los segmentos.
    let n = seg_idx;
    let mut concat_inputs = String::new();
    for i in 0..n {
        concat_inputs.push_str(&format!("[v{}]", i));
    }
    filter.push_str(&format!("{}concat=n={}:v=1:a=0[vout]", concat_inputs, n));

    let output = cmd
        .args([
            "-filter_complex", &filter,
            "-map", "[vout]",
            "-an",
            "-r", "30",
            "-c:v", "libx264",
            "-preset", "veryfast",
            "-crf", "23",
            "-fps_mode", "cfr",
            "-y",
            output_path,
        ])
        .output()
        .map_err(|e| format!("FFmpeg execution failed: {}", e))?;

    if output.status.success() {
        Ok(format!("Video exported: {}", output_path))
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}

pub fn overlay_images_with_timeline(
    video_path: &str,
    overlays: &[OverlaySegment],
    output_path: &str,
    resource_dir: &Path,
    video_start_time: f64,
    video_end_time: f64,
    output_width: i32,
    output_height: i32,
) -> Result<String, String> {
    let ffmpeg = find_ffmpeg(resource_dir)?;
    let output_dir = Path::new(output_path).parent().unwrap().to_path_buf();
    std::fs::create_dir_all(&output_dir).map_err(|e| format!("Failed to create output dir: {}", e))?;

    let mut cmd = Command::new(ffmpeg);
    cmd.arg("-i").arg(video_path);
    for seg in overlays {
        cmd.arg("-i").arg(&seg.overlay_path);
    }

    // Build filter: trim video+audio to event range, force square pixels, then overlay
    let has_audio = video_has_audio(video_path, resource_dir);
    let mut filter = format!(
        "[0:v]trim=start={:.3}:end={:.3},setpts=PTS-STARTPTS,scale={}:{}:flags=bilinear,setsar=1[v0];",
        video_start_time, video_end_time, output_width, output_height,
    );
    if has_audio {
        filter.push_str(&format!(
            "[0:a]atrim=start={:.3}:end={:.3},asetpts=PTS-STARTPTS[a0];",
            video_start_time, video_end_time,
        ));
    } else {
        filter.push_str(&format!(
            "anullsrc=r=48000:cl=stereo,atrim=start=0:end={:.3},asetpts=PTS-STARTPTS,aformat=sample_rates=48000:channel_layouts=stereo[a0];",
            (video_end_time - video_start_time).max(0.0),
        ));
    }

    let n = overlays.len();
    if n == 0 {
        filter.push_str("[v0]null[vout]");
    } else {
        for (i, seg) in overlays.iter().enumerate() {
            let prev = if i == 0 {
                "[v0]".to_string()
            } else {
                format!("[tmp{}]", i)
            };
            let cur = format!("[{}:v]", i + 1);
            let suffix = if i == n - 1 {
                "[vout]".to_string()
            } else {
                format!("[tmp{}]", i + 1)
            };
            filter.push_str(&format!(
                "{}{}overlay=enable=between(t\\,{}\\,{}){}",
                prev, cur, seg.start_time, seg.end_time, suffix
            ));
            if i < n - 1 {
                filter.push(';');
            }
        }
    }

    let output = cmd
        .args([
            "-filter_complex",
            &filter,
            "-map",
            "[vout]",
            "-map",
            "[a0]",
            "-c:v",
            "libx264",
            "-preset",
            "medium",
            "-crf",
            "23",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
            "-fps_mode",
            "cfr",
            "-shortest",
            "-y",
            output_path,
        ])
        .output()
        .map_err(|e| format!("FFmpeg execution failed: {}", e))?;

    if output.status.success() {
        Ok(format!("Video exported: {}", output_path))
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}

pub fn finalize_live_segments(segments: &[PathBuf], output: &Path, resource_dir: &Path) -> Result<String, String> {
    if segments.is_empty() {
        return Err("No hay segmentos de grabación para finalizar".into());
    }
    let ffmpeg = find_ffmpeg(resource_dir)?;
    let output_dir = Path::new(output).parent().unwrap();
    std::fs::create_dir_all(output_dir).map_err(|e| format!("Failed to create output dir: {}", e))?;

    let status = if segments.len() == 1 {
        Command::new(&ffmpeg)
            .args([
                "-y",
                "-i", segments[0].to_str().unwrap(),
                "-map", "0",
                "-c", "copy",
                output.to_str().unwrap(),
            ])
            .output()
            .map_err(|e| format!("FFmpeg execution failed: {}", e))?
    } else {
        let list_path = output_dir.join("scua-concat-list.txt");
        let mut list_file = String::new();
        for seg in segments {
            let path_str = seg.to_string_lossy().replace('\\', "/");
            list_file.push_str(&format!("file '{}'\n", path_str));
        }
        std::fs::write(&list_path, &list_file).map_err(|e| format!("Failed to write concat list: {}", e))?;
        let result = Command::new(&ffmpeg)
            .args([
                "-y",
                "-f", "concat",
                "-safe", "0",
                "-i", list_path.to_str().unwrap(),
                "-map", "0",
                "-c", "copy",
                output.to_str().unwrap(),
            ])
            .output()
            .map_err(|e| format!("FFmpeg execution failed: {}", e))?;
        let _ = std::fs::remove_file(&list_path);
        result
    };

    if status.status.success() {
        Ok(format!("Finalized: {}", output.display()))
    } else {
        Err(String::from_utf8_lossy(&status.stderr).to_string())
    }
}

pub fn overlay_image_on_video(video_path: &str, overlay_path: &str, output_path: &str, resource_dir: &Path) -> Result<String, String> {
    let ffmpeg = find_ffmpeg(resource_dir)?;
    let output_dir = Path::new(output_path).parent().unwrap();
    std::fs::create_dir_all(output_dir).map_err(|e| format!("Failed to create output dir: {}", e))?;

    let output = Command::new(ffmpeg)
        .args([
            "-i", video_path,
            "-i", overlay_path,
            "-filter_complex", "[0:v][1:v]overlay[out]",
            "-map", "[out]",
            "-map", "0:a?",
            "-c:v", "libx264",
            "-preset", "medium",
            "-crf", "23",
            "-c:a", "aac",
            "-b:a", "128k",
            "-fps_mode", "cfr",
            "-y",
            output_path,
        ])
        .output()
        .map_err(|e| format!("FFmpeg execution failed: {}", e))?;

    if output.status.success() {
        Ok(format!("Video exported: {}", output_path))
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}
