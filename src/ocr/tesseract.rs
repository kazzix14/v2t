use std::cell::RefCell;
use std::path::Path;

use leptess::{LepTess, Variable};
use tracing::debug;

use super::{OcrBlock, OcrEngine, OcrResult};
use crate::error::OcrError;

pub struct TesseractEngine {
    lang: String,
}

impl TesseractEngine {
    pub fn new(lang: &str) -> Result<Self, OcrError> {
        {
            let mut lt = LepTess::new(None, lang)
                .map_err(|e| OcrError::InitFailed(format!("tesseract init: {e}")))?;
            lt.set_variable(Variable::TesseditPagesegMode, "3")
                .map_err(|e| OcrError::InitFailed(format!("set PSM: {e}")))?;
        }
        debug!(lang, "tesseract engine initialized");
        Ok(Self {
            lang: lang.to_string(),
        })
    }
}

thread_local! {
    static TESS_INSTANCE: RefCell<Option<LepTess>> = const { RefCell::new(None) };
}

impl OcrEngine for TesseractEngine {
    fn name(&self) -> &str {
        "tesseract"
    }

    fn version(&self) -> String {
        tesseract_plumbing::version().to_string_lossy().into_owned()
    }

    fn recognize(&self, image_path: &Path) -> Result<OcrResult, OcrError> {
        TESS_INSTANCE.with(|cell| {
            let mut borrow = cell.borrow_mut();
            let lt = match borrow.as_mut() {
                Some(lt) => lt,
                None => {
                    let instance = LepTess::new(None, &self.lang).map_err(|e| {
                        OcrError::InitFailed(format!("thread-local tesseract init: {e}"))
                    })?;
                    *borrow = Some(instance);
                    borrow.as_mut().unwrap()
                }
            };

            let image_bytes =
                std::fs::read(image_path).map_err(|e| OcrError::RecognitionFailed {
                    path: image_path.to_path_buf(),
                    message: format!("read file: {e}"),
                })?;

            lt.set_image_from_mem(&image_bytes)
                .map_err(|e| OcrError::RecognitionFailed {
                    path: image_path.to_path_buf(),
                    message: format!("set_image: {e}"),
                })?;

            lt.set_variable(Variable::TesseditPagesegMode, "3")
                .map_err(|e| OcrError::RecognitionFailed {
                    path: image_path.to_path_buf(),
                    message: format!("set PSM: {e}"),
                })?;

            let text = lt
                .get_utf8_text()
                .map_err(|e| OcrError::RecognitionFailed {
                    path: image_path.to_path_buf(),
                    message: format!("get_utf8_text: {e}"),
                })?;

            let blocks = extract_blocks(lt, image_path)?;

            Ok(OcrResult {
                text: text.trim().to_string(),
                blocks,
            })
        })
    }
}

fn extract_blocks(lt: &mut LepTess, _image_path: &Path) -> Result<Vec<OcrBlock>, OcrError> {
    let boxa = match lt.get_component_boxes(leptess::capi::TessPageIteratorLevel_RIL_BLOCK, true) {
        Some(boxa) => boxa,
        None => return Ok(Vec::new()),
    };

    let mut blocks = Vec::new();

    for b in &boxa {
        let geom = b.get_geometry();
        let bbox = [geom.x as u32, geom.y as u32, geom.w as u32, geom.h as u32];

        lt.set_rectangle(geom.x, geom.y, geom.w, geom.h);

        let block_text = lt.get_utf8_text().unwrap_or_default();
        let confidence = lt.mean_text_conf() as f32 / 100.0;

        let trimmed = block_text.trim().to_string();
        if !trimmed.is_empty() {
            blocks.push(OcrBlock {
                text: trimmed,
                bbox,
                confidence,
            });
        }
    }

    Ok(blocks)
}
