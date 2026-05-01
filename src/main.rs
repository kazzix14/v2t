mod cli;
mod error;
mod ffmpeg;
mod index;
mod ocr;
mod pipeline;

use clap::Parser;
use tracing_subscriber::EnvFilter;

fn main() {
    let args = cli::Args::parse();

    let filter = if args.verbose {
        EnvFilter::new("video_ocr_index=debug")
    } else {
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"))
    };

    tracing_subscriber::fmt().with_env_filter(filter).init();

    if let Err(e) = pipeline::run(&args) {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}
