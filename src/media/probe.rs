use crate::db::models::VideoMeta;
use serde_json::Value;
use std::time::Duration;
use tokio::process::Command;

/// Batas waktu satu pemanggilan ffprobe; file korup/lambat tidak boleh
/// menahan task worker selamanya.
const PROBE_TIMEOUT: Duration = Duration::from_secs(15);

pub fn is_codec_allowed(codec: &str) -> bool {
    let lower = codec.to_lowercase();
    lower == "h264" || lower == "avc1"
}

fn parse_rate(s: &str) -> Option<f64> {
    if s.is_empty() || s == "0/0" || s == "N/A" {
        return None;
    }
    let parts: Vec<&str> = s.split('/').collect();
    let value = if parts.len() == 2 {
        let num: f64 = parts[0].parse().ok()?;
        let den: f64 = parts[1].parse().ok()?;
        if den > 0.0 {
            num / den
        } else {
            return None;
        }
    } else {
        s.parse::<f64>().ok()?
    };
    if !value.is_finite() || value <= 0.0 {
        return None;
    }
    Some((value * 1000.0).round() / 1000.0)
}

pub async fn probe_video(file_path: &str) -> Result<VideoMeta, String> {
    let mut cmd = Command::new("ffprobe");
    cmd.args([
        "-v",
        "error",
        // Hanya file lokal/pipe: input tak bisa menyuruh ffprobe membaca URL lain.
        "-protocol_whitelist",
        "file,pipe",
        "-show_entries",
        "format=duration:stream=codec_type,width,height,codec_name,r_frame_rate,avg_frame_rate,side_data_list:stream_side_data=rotation:stream_tags=rotate",
        "-of",
        "json",
        // Pemisah opsi/argumen: path yang dimulai '-' tidak ditafsirkan sebagai opsi.
        "--",
    ])
    .arg(file_path)
    // Proses anak dibunuh kalau future di-drop (timeout / task dibatalkan).
    .kill_on_drop(true);

    let output = tokio::time::timeout(PROBE_TIMEOUT, cmd.output())
        .await
        .map_err(|_| format!("ffprobe timed out after {}s", PROBE_TIMEOUT.as_secs()))?
        .map_err(|e| format!("Failed to execute ffprobe: {}", e))?;

    if !output.status.success() {
        let err_str = String::from_utf8_lossy(&output.stderr);
        return Err(format!("ffprobe exited with error: {}", err_str));
    }

    let json: Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Invalid ffprobe JSON output: {}", e))?;

    let duration = json
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(|d| d.as_str())
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|d| d.is_finite() && *d >= 0.0)
        .map(|d| d.round() as i64);

    let streams = json
        .get("streams")
        .and_then(|s| s.as_array())
        .ok_or_else(|| "No streams found in video".to_string())?;

    let video_stream = streams
        .iter()
        .find(|s| s.get("codec_type").and_then(|c| c.as_str()) == Some("video"))
        .ok_or_else(|| "No video stream found".to_string())?;

    let mut width = video_stream.get("width").and_then(|w| w.as_i64());
    let mut height = video_stream.get("height").and_then(|h| h.as_i64());
    let codec = video_stream
        .get("codec_name")
        .and_then(|c| c.as_str())
        .map(|s| s.to_string());

    // Check side_data_list rotation or tags.rotate
    let mut rotation_deg: Option<i64> = None;
    if let Some(side_data) = video_stream
        .get("side_data_list")
        .and_then(|sd| sd.as_array())
    {
        for sd in side_data {
            if let Some(rot) = sd
                .get("rotation")
                .and_then(|r| r.as_i64().or_else(|| r.as_f64().map(|f| f as i64)))
            {
                rotation_deg = Some(rot);
                break;
            }
        }
    }
    if rotation_deg.is_none() {
        if let Some(tags) = video_stream.get("tags") {
            if let Some(rot_str) = tags.get("rotate").and_then(|r| r.as_str()) {
                rotation_deg = rot_str.parse::<i64>().ok();
            }
        }
    }

    if let Some(deg) = rotation_deg {
        let normalized = ((deg % 360) + 360) % 360;
        if normalized == 90 || normalized == 270 {
            std::mem::swap(&mut width, &mut height);
        }
    }

    // avg_frame_rate lebih stabil untuk VFR; r_frame_rate hanya fallback.
    let avg_fps = video_stream
        .get("avg_frame_rate")
        .and_then(|r| r.as_str())
        .and_then(parse_rate);
    let r_fps = video_stream
        .get("r_frame_rate")
        .and_then(|r| r.as_str())
        .and_then(parse_rate);
    let fps = avg_fps.or(r_fps);

    let is_portrait = match (width, height) {
        (Some(w), Some(h)) => h > w,
        _ => false,
    };

    Ok(VideoMeta {
        duration,
        width,
        height,
        is_portrait,
        fps,
        codec,
    })
}
