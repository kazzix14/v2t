use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum FfmpegError {
    #[error("ffprobe not found in PATH. Install ffmpeg first.")]
    FfprobeNotFound,

    #[error("ffmpeg not found in PATH. Install ffmpeg first.")]
    FfmpegNotFound,

    #[error("ffprobe failed for {path}: {message}")]
    ProbeFailed { path: PathBuf, message: String },

    #[error("ffmpeg frame extraction failed: {0}")]
    ExtractionFailed(String),

    #[error("failed to parse ffprobe output: {0}")]
    ParseError(String),
}

#[derive(Debug, thiserror::Error)]
pub enum OcrError {
    #[error("OCR initialization failed: {0}")]
    InitFailed(String),

    #[error("OCR recognition failed for {path}: {message}")]
    RecognitionFailed { path: PathBuf, message: String },
}

#[derive(Debug, thiserror::Error)]
pub enum IndexError {
    #[error("output directory {0} already exists and is not empty (use --overwrite)")]
    OutputNotEmpty(PathBuf),

    #[error("failed to write index.json: {0}")]
    WriteFailed(String),
}
