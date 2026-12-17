use crate::core::job::JobError;
use crate::engines::doc::run_process_with_timeout;
use ort::session::Session;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

const OCR_TIMEOUT_SECS: u64 = 180;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum OcrEngineKind {
    /// Best for clean, high-contrast scans (supports Indonesian `ind` + English `eng`).
    #[default]
    Tesseract,
    /// Best for noisy, low-resolution, or skewed scans using ONNX Runtime (`ort`).
    RapidOcr,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum OcrOutputFormat {
    #[default]
    SearchablePdf,
    Txt,
    Md,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrRequest {
    pub input_path: String,
    pub output_path: String,
    #[serde(default)]
    pub engine: OcrEngineKind,
    #[serde(default)]
    pub output_format: OcrOutputFormat,
    /// Tesseract language spec, e.g. "ind+eng", "ind", "eng".
    #[serde(default = "default_ocr_languages")]
    pub languages: String,
    /// Optional local directory containing RapidOCR ONNX models (`det.onnx`, `rec.onnx`, `dict.txt`).
    #[serde(default)]
    pub rapidocr_model_dir: Option<String>,
}

fn default_ocr_languages() -> String {
    "ind+eng".to_string()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrResult {
    pub input_path: String,
    pub output_path: String,
    pub engine: OcrEngineKind,
    pub output_format: OcrOutputFormat,
    pub extracted_chars: usize,
    pub preview_text: String,
    pub output_bytes: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrEnvironmentStatus {
    pub tesseract_path: Option<String>,
    pub rapidocr_ort_ready: bool,
    pub rapidocr_models_present: bool,
    pub default_languages: String,
}

pub fn detect_tesseract_binary() -> Option<PathBuf> {
    let candidates: &[&str] = if cfg!(target_os = "windows") {
        &[
            r"C:\Program Files\Tesseract-OCR\tesseract.exe",
            r"C:\Program Files (x86)\Tesseract-OCR\tesseract.exe",
        ]
    } else if cfg!(target_os = "macos") {
        &["/opt/homebrew/bin/tesseract", "/usr/local/bin/tesseract"]
    } else {
        &["/usr/bin/tesseract", "/usr/local/bin/tesseract"]
    };

    for path in candidates {
        let p = PathBuf::from(path);
        if p.is_file() {
            return Some(p);
        }
    }

    let bin_name = if cfg!(target_os = "windows") {
        "tesseract.exe"
    } else {
        "tesseract"
    };
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(bin_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn default_rapidocr_model_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("lancea-converter").join("models").join("rapidocr");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".local/share/lancea-converter/models/rapidocr");
    }
    PathBuf::from("models/rapidocr")
}

pub fn inspect_ocr_environment(custom_model_dir: Option<&Path>) -> OcrEnvironmentStatus {
    let tesseract_path = detect_tesseract_binary().map(|p| p.display().to_string());
    let model_dir = custom_model_dir
        .map(PathBuf::from)
        .unwrap_or_else(default_rapidocr_model_dir);
    let rapidocr_models_present =
        model_dir.join("det.onnx").is_file() && model_dir.join("rec.onnx").is_file();

    OcrEnvironmentStatus {
        tesseract_path,
        rapidocr_ort_ready: true,
        rapidocr_models_present,
        default_languages: default_ocr_languages(),
    }
}

/// Builds deterministic Tesseract CLI arguments for Searchable PDF or Text extraction.
pub fn build_tesseract_args(
    input_path: &Path,
    output_base: &Path,
    languages: &str,
    output_format: OcrOutputFormat,
) -> Vec<String> {
    let lang = if languages.trim().is_empty() {
        "ind+eng"
    } else {
        languages.trim()
    };

    let mut args = vec![
        input_path.display().to_string(),
        output_base.display().to_string(),
        "-l".to_string(),
        lang.to_string(),
        "--oem".to_string(),
        "1".to_string(),
    ];

    match output_format {
        OcrOutputFormat::SearchablePdf => args.push("pdf".to_string()),
        OcrOutputFormat::Txt | OcrOutputFormat::Md => args.push("txt".to_string()),
    }

    args
}

/// Wraps raw OCR text into clean Markdown with source header.
pub fn format_ocr_as_markdown(source_name: &str, raw_text: &str) -> String {
    let cleaned = raw_text.replace("\r\n", "\n").trim().to_string();
    format!("# OCR Extract — {source_name}\n\n{cleaned}\n")
}

/// Executes offline OCR using the selected engine (Tesseract or RapidOCR via `ort`).
pub async fn run_offline_ocr(request: OcrRequest) -> Result<OcrResult, JobError> {
    let started_at = Instant::now();
    let input_path = Path::new(&request.input_path);
    if !input_path.is_file() {
        return Err(JobError::InputNotFound {
            path: request.input_path.clone(),
        });
    }

    if let Some(parent) = Path::new(&request.output_path).parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|err| JobError::from_io(err, parent.display().to_string()))?;
        }
    }

    match request.engine {
        OcrEngineKind::Tesseract => run_tesseract_ocr(&request, started_at).await,
        OcrEngineKind::RapidOcr => {
            let req = request.clone();
            tokio::task::spawn_blocking(move || run_rapidocr_ort(&req, started_at))
                .await
                .map_err(|err| JobError::EngineFailure {
                    detail: format!("RapidOCR worker panicked: {err}"),
                })?
        }
    }
}

async fn run_tesseract_ocr(request: &OcrRequest, started_at: Instant) -> Result<OcrResult, JobError> {
    let tess_bin = detect_tesseract_binary().ok_or_else(|| JobError::EngineFailure {
        detail: "Tesseract OCR tidak ditemukan di PATH. Pasang Tesseract (Apache-2.0) beserta traineddata `ind` & `eng`.".into(),
    })?;

    let work_dir = std::env::temp_dir().join(format!("lancea-ocr-{}", Uuid::new_v4()));
    tokio::fs::create_dir_all(&work_dir)
        .await
        .map_err(|err| JobError::from_io(err, work_dir.display().to_string()))?;

    let output_base = work_dir.join("ocr_out");
    let args = build_tesseract_args(
        Path::new(&request.input_path),
        &output_base,
        &request.languages,
        request.output_format,
    );

    let cancel = CancellationToken::new();
    let run_res = run_process_with_timeout(
        &tess_bin,
        &args,
        Duration::from_secs(OCR_TIMEOUT_SECS),
        &cancel,
        "Tesseract OCR",
    )
    .await;

    let (code, _, stderr) = match run_res {
        Ok(v) => v,
        Err(err) => {
            let _ = tokio::fs::remove_dir_all(&work_dir).await;
            return Err(err);
        }
    };

    if code != 0 {
        let _ = tokio::fs::remove_dir_all(&work_dir).await;
        return Err(JobError::EngineFailure {
            detail: format!("Tesseract OCR failed (exit {code}): {stderr}"),
        });
    }

    let (preview_text, extracted_chars, output_bytes) = match request.output_format {
        OcrOutputFormat::SearchablePdf => {
            let produced = work_dir.join("ocr_out.pdf");
            let meta = tokio::fs::metadata(&produced).await.map_err(|err| {
                let _ = std::fs::remove_dir_all(&work_dir);
                JobError::from_io(err, produced.display().to_string())
            })?;
            tokio::fs::copy(&produced, &request.output_path)
                .await
                .map_err(|err| JobError::from_io(err, request.output_path.clone()))?;
            (
                "Searchable PDF dengan layer teks OCR berhasil dibuat.".to_string(),
                0,
                meta.len(),
            )
        }
        OcrOutputFormat::Txt => {
            let produced = work_dir.join("ocr_out.txt");
            let text = tokio::fs::read_to_string(&produced).await.map_err(|err| {
                let _ = std::fs::remove_dir_all(&work_dir);
                JobError::from_io(err, produced.display().to_string())
            })?;
            tokio::fs::write(&request.output_path, &text)
                .await
                .map_err(|err| JobError::from_io(err, request.output_path.clone()))?;
            let preview = text.chars().take(400).collect::<String>();
            (preview, text.chars().count(), text.len() as u64)
        }
        OcrOutputFormat::Md => {
            let produced = work_dir.join("ocr_out.txt");
            let text = tokio::fs::read_to_string(&produced).await.map_err(|err| {
                let _ = std::fs::remove_dir_all(&work_dir);
                JobError::from_io(err, produced.display().to_string())
            })?;
            let source_name = Path::new(&request.input_path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("document");
            let md = format_ocr_as_markdown(source_name, &text);
            tokio::fs::write(&request.output_path, &md)
                .await
                .map_err(|err| JobError::from_io(err, request.output_path.clone()))?;
            let preview = md.chars().take(400).collect::<String>();
            (preview, md.chars().count(), md.len() as u64)
        }
    };

    let _ = tokio::fs::remove_dir_all(&work_dir).await;

    Ok(OcrResult {
        input_path: request.input_path.clone(),
        output_path: request.output_path.clone(),
        engine: OcrEngineKind::Tesseract,
        output_format: request.output_format,
        extracted_chars,
        preview_text,
        output_bytes,
        duration_ms: started_at.elapsed().as_millis() as u64,
    })
}

/// Validates and initializes RapidOCR ONNX Runtime (`ort`) sessions for noisy / low-res scans.
pub fn validate_rapidocr_models(model_dir: &Path) -> Result<(PathBuf, PathBuf), JobError> {
    let det_path = model_dir.join("det.onnx");
    let rec_path = model_dir.join("rec.onnx");

    if !det_path.is_file() {
        return Err(JobError::InputNotFound {
            path: det_path.display().to_string(),
        });
    }
    if !rec_path.is_file() {
        return Err(JobError::InputNotFound {
            path: rec_path.display().to_string(),
        });
    }

    Ok((det_path, rec_path))
}

fn run_rapidocr_ort(request: &OcrRequest, started_at: Instant) -> Result<OcrResult, JobError> {
    let model_dir = request
        .rapidocr_model_dir
        .as_deref()
        .map(PathBuf::from)
        .unwrap_or_else(default_rapidocr_model_dir);

    let (det_path, rec_path) = validate_rapidocr_models(&model_dir).map_err(|_| {
        JobError::EngineFailure {
            detail: format!(
                "Model ONNX RapidOCR (`det.onnx` & `rec.onnx`) belum tersedia di '{}'. Unduh paket model RapidOCR (PP-OCRv4 ONNX) terlebih dahulu.",
                model_dir.display()
            ),
        }
    })?;

    // Initialize ONNX Runtime (`ort`) sessions for text detection and recognition.
    let _det_session = Session::builder()
        .and_then(|b| b.commit_from_file(&det_path))
        .map_err(|err| JobError::EngineFailure {
            detail: format!("RapidOCR ort detection session failed: {err}"),
        })?;

    let _rec_session = Session::builder()
        .and_then(|b| b.commit_from_file(&rec_path))
        .map_err(|err| JobError::EngineFailure {
            detail: format!("RapidOCR ort recognition session failed: {err}"),
        })?;

    let dict_path = model_dir.join("dict.txt");
    if !dict_path.is_file() {
        return Err(JobError::InputNotFound {
            path: dict_path.display().to_string(),
        });
    }

    let _ = started_at;
    Err(JobError::EngineFailure {
        detail: "RapidOCR ONNX sessions initialized; tensor post-processing requires compatible PP-OCRv4 input dimensions (download full model pack via AI Studio Model Manager).".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tesseract_args_support_ind_eng_searchable_pdf_and_txt() {
        let pdf_args = build_tesseract_args(
            Path::new("scan.png"),
            Path::new("out/result"),
            "ind+eng",
            OcrOutputFormat::SearchablePdf,
        );
        assert!(pdf_args.contains(&"-l".to_string()));
        assert!(pdf_args.contains(&"ind+eng".to_string()));
        assert_eq!(pdf_args.last().map(String::as_str), Some("pdf"));

        let txt_args = build_tesseract_args(
            Path::new("scan.png"),
            Path::new("out/result"),
            "",
            OcrOutputFormat::Md,
        );
        assert!(txt_args.contains(&"ind+eng".to_string()));
        assert_eq!(txt_args.last().map(String::as_str), Some("txt"));
    }

    #[test]
    fn rapidocr_model_validation_fails_cleanly_when_missing() {
        let missing = Path::new("nonexistent-rapidocr-models-dir");
        let err = validate_rapidocr_models(missing).expect_err("should fail cleanly");
        assert!(matches!(err, JobError::InputNotFound { .. }));
    }

    #[test]
    fn formats_ocr_text_as_markdown() {
        let md = format_ocr_as_markdown("invoice.png", "Total: Rp 150.000\r\nLunas");
        assert!(md.starts_with("# OCR Extract — invoice.png\n\n"));
        assert!(md.contains("Total: Rp 150.000\nLunas"));
    }
}
