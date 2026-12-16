pub mod image;
pub mod passthrough;
pub mod vector;

use crate::core::job::ConverterEngine;
use std::sync::Arc;

/// Returns the ordered list of registered conversion engines.
/// Specific domain engines are matched first before falling back to the streaming baseline.
pub fn default_engines() -> Vec<Arc<dyn ConverterEngine>> {
    vec![
        Arc::new(vector::VectorEngine),
        Arc::new(image::WebImageEngine),
        Arc::new(passthrough::StreamingBaselineEngine),
    ]
}
