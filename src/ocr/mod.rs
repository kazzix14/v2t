pub mod tesseract;

use std::path::Path;

use crate::error::OcrError;

pub struct OcrResult {
    pub text: String,
    pub blocks: Vec<OcrBlock>,
}

pub struct OcrBlock {
    pub text: String,
    pub bbox: [u32; 4],
    pub confidence: f32,
}

pub trait OcrEngine: Send + Sync {
    fn name(&self) -> &str;
    fn version(&self) -> String;
    fn recognize(&self, image_path: &Path) -> Result<OcrResult, OcrError>;
}
