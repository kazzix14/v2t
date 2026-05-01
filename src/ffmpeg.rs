use std::path::{Path, PathBuf};
use std::process::Command;

use tracing::{debug, info};

use crate::cli::ImageFormat;
use crate::error::FfmpegError;

#[derive(Debug, Clone)]
pub struct VideoMeta {
    pub path: PathBuf,
    pub duration_sec: f64,
    pub width: u32,
    pub height: u32,
    pub container_fps: f64,
}

pub fn check_ffmpeg_available() -> Result<(), FfmpegError> {
    Command::new("ffprobe")
        .arg("--version")
        .output()
        .map_err(|_| FfmpegError::FfprobeNotFound)?;
    Command::new("ffmpeg")
        .arg("-version")
        .output()
        .map_err(|_| FfmpegError::FfmpegNotFound)?;
    Ok(())
}

pub fn probe(input: &Path) -> Result<VideoMeta, FfmpegError> {
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(input)
        .output()
        .map_err(|_| FfmpegError::FfprobeNotFound)?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(FfmpegError::ProbeFailed {
            path: input.to_path_buf(),
            message: stderr.to_string(),
        });
    }

    let json: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| FfmpegError::ParseError(e.to_string()))?;

    let video_stream = json["streams"]
        .as_array()
        .and_then(|streams| {
            streams
                .iter()
                .find(|s| s["codec_type"].as_str() == Some("video"))
        })
        .ok_or_else(|| FfmpegError::ParseError("no video stream found".into()))?;

    let width = video_stream["width"]
        .as_u64()
        .ok_or_else(|| FfmpegError::ParseError("missing width".into()))? as u32;
    let height = video_stream["height"]
        .as_u64()
        .ok_or_else(|| FfmpegError::ParseError("missing height".into()))? as u32;

    let container_fps = parse_fps(video_stream["r_frame_rate"].as_str().unwrap_or("30/1"));

    let duration_sec = json["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .or_else(|| {
            video_stream["duration"]
                .as_str()
                .and_then(|s| s.parse::<f64>().ok())
        })
        .unwrap_or(0.0);

    debug!(
        duration_sec,
        width, height, container_fps, "probed video metadata"
    );

    Ok(VideoMeta {
        path: input.to_path_buf(),
        duration_sec,
        width,
        height,
        container_fps,
    })
}

fn parse_fps(rational: &str) -> f64 {
    if let Some((num, den)) = rational.split_once('/') {
        let n: f64 = num.parse().unwrap_or(30.0);
        let d: f64 = den.parse().unwrap_or(1.0);
        if d == 0.0 { 30.0 } else { n / d }
    } else {
        rational.parse().unwrap_or(30.0)
    }
}

pub struct ExtractedFrames {
    pub frames: Vec<FrameFile>,
}

#[derive(Debug, Clone)]
pub struct FrameFile {
    pub index: usize,
    pub path: PathBuf,
}

pub fn extract_frames(
    input: &Path,
    output_dir: &Path,
    fps: f64,
    format: ImageFormat,
) -> Result<ExtractedFrames, FfmpegError> {
    let frames_dir = output_dir.join("frames");
    std::fs::create_dir_all(&frames_dir)
        .map_err(|e| FfmpegError::ExtractionFailed(e.to_string()))?;

    let pattern = frames_dir.join(format!("%06d.{}", format.extension()));

    info!("extracting frames at {} fps", fps);

    let output = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "warning"])
        .arg("-i")
        .arg(input)
        .arg("-vf")
        .arg(format!("fps={fps}"))
        .args(["-vsync", "vfr"])
        .arg(&pattern)
        .output()
        .map_err(|_| FfmpegError::FfmpegNotFound)?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(FfmpegError::ExtractionFailed(stderr.to_string()));
    }

    let stderr_msg = String::from_utf8_lossy(&output.stderr);
    if !stderr_msg.is_empty() {
        info!("ffmpeg: {}", stderr_msg.trim());
    }

    let ext = format.extension();
    let mut paths: Vec<PathBuf> = walkdir::WalkDir::new(&frames_dir)
        .min_depth(1)
        .max_depth(1)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == ext))
        .map(|e| e.into_path())
        .collect();

    paths.sort();

    let frames: Vec<FrameFile> = paths
        .into_iter()
        .enumerate()
        .map(|(i, path)| FrameFile { index: i, path })
        .collect();

    info!("extracted {} frames", frames.len());

    Ok(ExtractedFrames { frames })
}
