use std::fs;
use std::io::BufWriter;
use std::path::Path;

use serde::{Deserialize, Serialize};
use tracing::info;

use crate::error::IndexError;

#[derive(Debug, Serialize, Deserialize)]
pub struct IndexJson {
    pub version: u32,
    pub source: SourceInfo,
    pub extraction: ExtractionInfo,
    pub ocr: OcrInfo,
    pub frames: Vec<FrameRecord>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SourceInfo {
    pub path: String,
    pub duration_sec: f64,
    pub width: u32,
    pub height: u32,
    pub container_fps: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExtractionInfo {
    pub fps: f64,
    pub frame_count: usize,
    pub image_format: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OcrInfo {
    pub engine: String,
    pub engine_version: String,
    pub lang: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FrameRecord {
    pub index: usize,
    pub timestamp_sec: f64,
    pub image_path: String,
    pub ocr: FrameOcr,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FrameOcr {
    Success {
        text: String,
        blocks: Vec<OcrBlockRecord>,
    },
    Error {
        error: String,
    },
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OcrBlockRecord {
    pub text: String,
    pub bbox: [u32; 4],
    pub confidence: f32,
}

pub fn write_index(index: &IndexJson, output_dir: &Path) -> Result<(), IndexError> {
    let final_path = output_dir.join("index.json");
    let tmp_path = output_dir.join("index.json.tmp");

    {
        let file =
            fs::File::create(&tmp_path).map_err(|e| IndexError::WriteFailed(e.to_string()))?;
        let writer = BufWriter::new(file);
        serde_json::to_writer_pretty(writer, index)
            .map_err(|e| IndexError::WriteFailed(e.to_string()))?;
    }

    fs::rename(&tmp_path, &final_path)
        .map_err(|e| IndexError::WriteFailed(format!("atomic rename: {e}")))?;

    info!("wrote {}", final_path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serde_roundtrip_success() {
        let index = IndexJson {
            version: 1,
            source: SourceInfo {
                path: "test.mp4".into(),
                duration_sec: 10.0,
                width: 1920,
                height: 1080,
                container_fps: 30.0,
            },
            extraction: ExtractionInfo {
                fps: 1.0,
                frame_count: 10,
                image_format: "png".into(),
            },
            ocr: OcrInfo {
                engine: "tesseract".into(),
                engine_version: "5.3.4".into(),
                lang: "jpn+eng".into(),
            },
            frames: vec![FrameRecord {
                index: 0,
                timestamp_sec: 0.0,
                image_path: "frames/000000.png".into(),
                ocr: FrameOcr::Success {
                    text: "hello world".into(),
                    blocks: vec![OcrBlockRecord {
                        text: "hello world".into(),
                        bbox: [10, 20, 200, 30],
                        confidence: 0.95,
                    }],
                },
            }],
        };

        let json = serde_json::to_string_pretty(&index).unwrap();
        let parsed: IndexJson = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.version, 1);
        assert_eq!(parsed.frames.len(), 1);
        assert_eq!(parsed.source.width, 1920);
    }

    #[test]
    fn serde_roundtrip_error_frame() {
        let frame = FrameRecord {
            index: 5,
            timestamp_sec: 5.0,
            image_path: "frames/000005.png".into(),
            ocr: FrameOcr::Error {
                error: "tesseract crashed".into(),
            },
        };

        let json = serde_json::to_string(&frame).unwrap();
        assert!(json.contains("\"error\""));

        let parsed: FrameRecord = serde_json::from_str(&json).unwrap();
        match parsed.ocr {
            FrameOcr::Error { error } => assert_eq!(error, "tesseract crashed"),
            FrameOcr::Success { .. } => panic!("expected error variant"),
        }
    }
}
