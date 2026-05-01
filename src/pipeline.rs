use std::path::Path;

use anyhow::{Context, Result, bail};
use indicatif::{ParallelProgressIterator, ProgressBar, ProgressStyle};
use rayon::prelude::*;
use tracing::{info, warn};

use crate::cli::Args;
use crate::error::IndexError;
use crate::ffmpeg::{self, FrameFile};
use crate::index::{
    ExtractionInfo, FrameOcr, FrameRecord, IndexJson, OcrBlockRecord, OcrInfo, SourceInfo,
    write_index,
};
use crate::ocr::OcrEngine;
use crate::ocr::tesseract::TesseractEngine;

pub fn run(args: &Args) -> Result<()> {
    validate_output_dir(&args.output, args.overwrite)?;

    ffmpeg::check_ffmpeg_available().context("ffmpeg/ffprobe availability check")?;

    let meta = ffmpeg::probe(&args.input).context("video probe")?;

    let extracted = ffmpeg::extract_frames(&args.input, &args.output, args.fps, args.image_format)
        .context("frame extraction")?;

    let engine = TesseractEngine::new(&args.lang).context("OCR engine init")?;

    let jobs = args.jobs.unwrap_or_else(num_cpus);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(jobs)
        .build()
        .context("rayon pool")?;

    info!(jobs, "starting parallel OCR");

    let frame_records = pool.install(|| run_ocr(&extracted.frames, &engine, args.fps));

    let index = IndexJson {
        version: 1,
        source: SourceInfo {
            path: meta.path.display().to_string(),
            duration_sec: meta.duration_sec,
            width: meta.width,
            height: meta.height,
            container_fps: meta.container_fps,
        },
        extraction: ExtractionInfo {
            fps: args.fps,
            frame_count: extracted.frames.len(),
            image_format: args.image_format.extension().to_string(),
        },
        ocr: OcrInfo {
            engine: engine.name().to_string(),
            engine_version: engine.version(),
            lang: args.lang.clone(),
        },
        frames: frame_records,
    };

    write_index(&index, &args.output).context("write index.json")?;

    info!(
        "done: {} frames processed, index written",
        extracted.frames.len()
    );

    Ok(())
}

fn validate_output_dir(output: &Path, overwrite: bool) -> Result<()> {
    if output.exists() {
        let has_content = std::fs::read_dir(output)
            .map(|mut d| d.next().is_some())
            .unwrap_or(false);

        if has_content && !overwrite {
            bail!(IndexError::OutputNotEmpty(output.to_path_buf()));
        }
    } else {
        std::fs::create_dir_all(output).context("create output directory")?;
    }
    Ok(())
}

fn run_ocr(frames: &[FrameFile], engine: &TesseractEngine, fps: f64) -> Vec<FrameRecord> {
    let pb = ProgressBar::new(frames.len() as u64);
    pb.set_style(
        ProgressStyle::with_template("[{elapsed_precise}] {bar:40.cyan/blue} {pos}/{len} ({eta})")
            .unwrap(),
    );

    let records: Vec<FrameRecord> = frames
        .par_iter()
        .progress_with(pb)
        .map(|frame| {
            let filename = frame
                .path
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or("unknown");
            let relative_path = format!("frames/{filename}");

            let ocr = match engine.recognize(&frame.path) {
                Ok(result) => FrameOcr::Success {
                    text: result.text,
                    blocks: result
                        .blocks
                        .into_iter()
                        .map(|b| OcrBlockRecord {
                            text: b.text,
                            bbox: b.bbox,
                            confidence: b.confidence,
                        })
                        .collect(),
                },
                Err(e) => {
                    warn!(frame_index = frame.index, error = %e, "OCR failed for frame");
                    FrameOcr::Error {
                        error: e.to_string(),
                    }
                }
            };

            FrameRecord {
                index: frame.index,
                timestamp_sec: frame.index as f64 / fps,
                image_path: relative_path,
                ocr,
            }
        })
        .collect();

    records
}

fn num_cpus() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
}
