use std::path::PathBuf;

use clap::Parser;

#[derive(Parser, Debug)]
#[command(name = "video-ocr-index")]
#[command(about = "Extract frames from video and run OCR to build a searchable index")]
pub struct Args {
    #[arg(short, long, help = "Input video path (any format ffmpeg can read)")]
    pub input: PathBuf,

    #[arg(short, long, help = "Output directory")]
    pub output: PathBuf,

    #[arg(long, default_value = "1.0", help = "Frame extraction FPS")]
    pub fps: f64,

    #[arg(long, default_value = "jpn+eng", help = "Tesseract language code")]
    pub lang: String,

    #[arg(short, long, help = "OCR parallelism (defaults to logical CPU count)")]
    pub jobs: Option<usize>,

    #[arg(long, default_value = "png", help = "Image format: png or jpg")]
    pub image_format: ImageFormat,

    #[arg(
        long,
        default_value = "false",
        help = "Overwrite non-empty output directory"
    )]
    pub overwrite: bool,

    #[arg(short, long, default_value = "false", help = "Enable debug logging")]
    pub verbose: bool,
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum ImageFormat {
    Png,
    Jpg,
}

impl ImageFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpg => "jpg",
        }
    }
}
