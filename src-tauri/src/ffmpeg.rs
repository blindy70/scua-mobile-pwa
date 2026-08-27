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

pub fn cut_clip(clip: &ClipExport, resource_dir: &Path) -> Result<String, String> {
    let ffmpeg = find_ffmpeg(resource_dir)?;
    let output_dir = Path::new(&clip.output_path).parent().unwrap();
    std::fs::create_dir_all(output_dir).map_err(|e| format!("Failed to create output dir: {}", e))?;

    let start_str = format!("{:.3}", clip.start_time);
    let duration_str = format!("{:.3}", clip.end_time - clip.start_time);

    let output = Command::new(ffmpeg)
        .args([
            "-ss", &start_str,
            "-i", &clip.input_path,
            "-t", &duration_str,
            "-c", "copy",
            "-avoid_negative_ts", "make_zero",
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
        let start_str = format!("{:.3}", clip.start_time);
        let duration_str = format!("{:.3}", clip.end_time - clip.start_time);
        let status = Command::new(&ffmpeg)
            .args([
                "-ss", &start_str,
                "-i", &clip.input_path,
                "-t", &duration_str,
                "-c", "copy",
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
    let mut filter = format!(
        "[0:v]trim=start={:.3}:end={:.3},setpts=PTS-STARTPTS,scale={}:{}:flags=bilinear,setsar=1[v0];\
         [0:a]atrim=start={:.3}:end={:.3},asetpts=PTS-STARTPTS[a0];",
        video_start_time, video_end_time, output_width, output_height,
        video_start_time, video_end_time,
    );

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
