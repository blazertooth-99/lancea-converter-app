pub mod ai;
pub mod doc;
pub mod image;
pub mod metadata;
pub mod ocr;
pub mod passthrough;
pub mod pdf;
pub mod raw;
pub mod vector;
pub mod video;

use crate::core::job::ConverterEngine;
use std::sync::Arc;

/// Returns the ordered list of registered conversion engines.
/// Specific domain engines are matched first before falling back to the streaming baseline.
pub fn default_engines() -> Vec<Arc<dyn ConverterEngine>> {
    vec![
        Arc::new(ai::AiStudioEngine),
        Arc::new(pdf::PdfDocumentEngine),
        Arc::new(video::VideoAudioEngine),
        Arc::new(raw::RawPhotoEngine),
        Arc::new(vector::VectorEngine),
        Arc::new(image::WebImageEngine),
        Arc::new(doc::OfficeDocEngine),
        Arc::new(passthrough::StreamingBaselineEngine),
    ]
}
