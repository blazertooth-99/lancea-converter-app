use crate::core::job::{
    CompressionMode, ConverterEngine, JobError, JobProgressEvent, JobRequest, JobResult,
    WorkerPoolKind,
};
use crate::engines::video::current_target_triple;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Instant;
use tauri::ipc::Channel;
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfToolkitReport {
    pub qpdf_available: bool,
    pub qpdf_path: Option<String>,
    pub pdfcpu_available: bool,
    pub pdfcpu_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfMergeRequest {
    pub input_paths: Vec<String>,
    pub output_path: String,
    #[serde(default)]
    pub custom_qpdf_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfSplitRequest {
    pub input_path: String,
    pub output_path: String,
    /// Page range expression, e.g. `"1-3,5"` or `"1-z"`.
    pub page_range: String,
    #[serde(default)]
    pub custom_qpdf_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfRotateRequest {
    pub input_path: String,
    pub output_path: String,
    /// Rotation angle in degrees: 90, 180, or 270.
    pub degrees: u16,
    /// Page range expression, e.g. `"1-z"` (all pages) or `"1,3-5"`.
    #[serde(default = "default_all_pages")]
    pub page_range: String,
    #[serde(default)]
    pub custom_qpdf_path: Option<String>,
}

fn default_all_pages() -> String {
    "1-z".to_string()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfEncryptRequest {
    pub input_path: String,
    pub output_path: String,
    pub user_password: String,
    pub owner_password: String,
    #[serde(default)]
    pub custom_qpdf_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfDecryptRequest {
    pub input_path: String,
    pub output_path: String,
    pub password: String,
    #[serde(default)]
    pub custom_qpdf_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfLinearizeRequest {
    pub input_path: String,
    pub output_path: String,
    #[serde(default)]
    pub custom_qpdf_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfToolkitOpResult {
    pub operation: String,
    pub output_path: String,
    pub output_bytes: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfCompressionOptions {
    /// Target DPI for Layer 2 internal image downsampling (e.g. 150 for web, 72 for compact).
    #[serde(default = "default_downsample_dpi")]
    pub image_dpi: u32,
    /// Linearize (Fast Web View) output after structural optimization.
    #[serde(default = "default_true")]
    pub linearize: bool,
    #[serde(default)]
    pub custom_qpdf_path: Option<String>,
    #[serde(default)]
    pub custom_pdfcpu_path: Option<String>,
}

fn default_downsample_dpi() -> u32 {
    150
}

fn default_true() -> bool {
    true
}

impl Default for PdfCompressionOptions {
    fn default() -> Self {
        Self {
            image_dpi: default_downsample_dpi(),
            linearize: true,
            custom_qpdf_path: None,
            custom_pdfcpu_path: None,
        }
    }
}

fn exe_suffix() -> &'static str {
    if cfg!(target_os = "windows") {
        ".exe"
    } else {
        ""
    }
}

/// Resolves an Apache-2.0 PDF sidecar binary (`qpdf` or `pdfcpu`) from:
/// 1. Custom user path
/// 2. Env var (`LANCEA_QPDF_PATH` / `LANCEA_PDFCPU_PATH`)
/// 3. Tauri sidecar (`<name>-<target-triple>[.exe]`, `<name>[.exe]`, `binaries/`)
/// 4. System `PATH`
pub fn resolve_pdf_tool_binary(
    tool_name: &str,
    env_key: &str,
    custom_path: Option<&str>,
) -> Option<PathBuf> {
    if let Some(custom) = custom_path.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(custom);
        if p.is_file() {
            return Some(p);
        }
    }

    if let Ok(env_val) = std::env::var(env_key) {
        let trimmed = env_val.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.is_file() {
                return Some(p);
            }
        }
    }

    let triple = current_target_triple();
    let suffix = exe_suffix();
    let triple_name = format!("{tool_name}-{triple}{suffix}");
    let plain_name = format!("{tool_name}{suffix}");

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            let candidates = [
                exe_dir.join(&triple_name),
                exe_dir.join(&plain_name),
                exe_dir.join("binaries").join(&triple_name),
                exe_dir
                    .parent()
                    .map(|p| p.join("binaries").join(&triple_name))
                    .unwrap_or_default(),
            ];
            for candidate in candidates {
                if !candidate.as_os_str().is_empty() && candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(&plain_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

pub fn probe_pdf_tools(
    custom_qpdf_path: Option<&str>,
    custom_pdfcpu_path: Option<&str>,
) -> PdfToolkitReport {
    let qpdf = resolve_pdf_tool_binary("qpdf", "LANCEA_QPDF_PATH", custom_qpdf_path);
    let pdfcpu = resolve_pdf_tool_binary("pdfcpu", "LANCEA_PDFCPU_PATH", custom_pdfcpu_path);
    PdfToolkitReport {
        qpdf_available: qpdf.is_some(),
        qpdf_path: qpdf.map(|p| p.to_string_lossy().into_owned()),
        pdfcpu_available: pdfcpu.is_some(),
        pdfcpu_path: pdfcpu.map(|p| p.to_string_lossy().into_owned()),
    }
}

/// Builds QPDF CLI arguments for merging multiple PDFs.
pub fn build_qpdf_merge_args(
    input_paths: &[String],
    output_path: &str,
) -> Result<Vec<String>, JobError> {
    if input_paths.len() < 2 {
        return Err(JobError::InvalidConfiguration {
            detail: "Merge PDF membutuhkan minimal 2 file input.".into(),
        });
    }
    let mut args = vec!["--empty".to_string(), "--pages".to_string()];
    for path in input_paths {
        args.push(path.clone());
        args.push("1-z".to_string());
    }
    args.push("--".to_string());
    args.push(output_path.to_string());
    Ok(args)
}

/// Builds QPDF CLI arguments for splitting/extracting a page range (`1-3,5`).
pub fn build_qpdf_split_args(
    input_path: &str,
    page_range: &str,
    output_path: &str,
) -> Result<Vec<String>, JobError> {
    let range = page_range.trim();
    if range.is_empty() {
        return Err(JobError::InvalidConfiguration {
            detail: "Rentang halaman split tidak boleh kosong (contoh: 1-3,5).".into(),
        });
    }
    Ok(vec![
        input_path.to_string(),
        "--pages".to_string(),
        ".".to_string(),
        range.to_string(),
        "--".to_string(),
        output_path.to_string(),
    ])
}

/// Builds QPDF CLI arguments for rotating pages (`90`, `180`, `270`).
pub fn build_qpdf_rotate_args(
    input_path: &str,
    degrees: u16,
    page_range: &str,
    output_path: &str,
) -> Result<Vec<String>, JobError> {
    if !matches!(degrees, 90 | 180 | 270) {
        return Err(JobError::InvalidConfiguration {
            detail: "Sudut rotasi PDF harus 90, 180, atau 270 derajat.".into(),
        });
    }
    let range = if page_range.trim().is_empty() {
        "1-z"
    } else {
        page_range.trim()
    };
    Ok(vec![
        input_path.to_string(),
        format!("--rotate=+{degrees}:{range}"),
        output_path.to_string(),
    ])
}

/// Builds QPDF CLI arguments for AES-256 encryption.
pub fn build_qpdf_encrypt_args(
    input_path: &str,
    user_password: &str,
    owner_password: &str,
    output_path: &str,
) -> Result<Vec<String>, JobError> {
    if user_password.is_empty() && owner_password.is_empty() {
        return Err(JobError::InvalidConfiguration {
            detail: "Password user atau owner wajib diisi untuk enkripsi AES-256.".into(),
        });
    }
    Ok(vec![
        "--encrypt".to_string(),
        user_password.to_string(),
        owner_password.to_string(),
        "256".to_string(),
        "--".to_string(),
        input_path.to_string(),
        output_path.to_string(),
    ])
}

/// Builds QPDF CLI arguments for decrypting a password-protected PDF.
pub fn build_qpdf_decrypt_args(
    input_path: &str,
    password: &str,
    output_path: &str,
) -> Vec<String> {
    vec![
        format!("--password={password}"),
        "--decrypt".to_string(),
        input_path.to_string(),
        output_path.to_string(),
    ]
}

/// Builds QPDF CLI arguments for Fast Web View linearization.
pub fn build_qpdf_linearize_args(input_path: &str, output_path: &str) -> Vec<String> {
    vec![
        "--linearize".to_string(),
        input_path.to_string(),
        output_path.to_string(),
    ]
}

/// Builds Layer 1 structural optimization arguments for QPDF.
pub fn build_qpdf_compress_layer1_args(
    input_path: &str,
    output_path: &str,
    linearize: bool,
) -> Vec<String> {
    let mut args = vec![
        "--object-streams=generate".to_string(),
        "--compress-streams=y".to_string(),
        "--recompress-flate".to_string(),
        "--stream-data=compress".to_string(),
    ];
    if linearize {
        args.push("--linearize".to_string());
    }
    args.push(input_path.to_string());
    args.push(output_path.to_string());
    args
}

async fn run_tool_command(
    program: &Path,
    args: &[String],
    cancel: Option<CancellationToken>,
) -> Result<(), JobError> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = cmd.spawn().map_err(|err| JobError::EngineFailure {
        detail: format!("Gagal menjalankan '{}': {err}", program.display()),
    })?;

    let output = if let Some(token) = cancel {
        tokio::select! {
            biased;
            _ = token.cancelled() => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                return Err(JobError::Cancelled);
            }
            res = child.wait_with_output() => res.map_err(|err| JobError::EngineFailure {
                detail: format!("Gagal menunggu proses '{}': {err}", program.display()),
            })?
        }
    } else {
        child
            .wait_with_output()
            .await
            .map_err(|err| JobError::EngineFailure {
                detail: format!("Gagal menunggu proses '{}': {err}", program.display()),
            })?
    };

    // QPDF returns exit code 3 for warnings (still produces valid output); fail on other non-zero codes.
    let code = output.status.code().unwrap_or(-1);
    if !output.status.success() && code != 3 {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(JobError::EngineFailure {
            detail: if stderr.is_empty() {
                format!("{} gagal dengan kode keluar {code}", program.display())
            } else {
                format!("{} gagal ({code}): {stderr}", program.display())
            },
        });
    }

    Ok(())
}

async fn ensure_parent_dir(path: &str) -> Result<(), JobError> {
    if let Some(parent) = Path::new(path).parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|err| JobError::from_io(err, parent.to_string_lossy()))?;
        }
    }
    Ok(())
}

fn require_qpdf(custom: Option<&str>) -> Result<PathBuf, JobError> {
    resolve_pdf_tool_binary("qpdf", "LANCEA_QPDF_PATH", custom).ok_or_else(|| {
        JobError::EngineFailure {
            detail: "Sidecar QPDF (Apache-2.0) tidak ditemukan. Tempatkan qpdf di src-tauri/binaries/ atau PATH sistem.".into(),
        }
    })
}

pub async fn pdf_merge(req: PdfMergeRequest) -> Result<PdfToolkitOpResult, JobError> {
    let started = Instant::now();
    let qpdf = require_qpdf(req.custom_qpdf_path.as_deref())?;
    ensure_parent_dir(&req.output_path).await?;
    let args = build_qpdf_merge_args(&req.input_paths, &req.output_path)?;
    run_tool_command(&qpdf, &args, None).await?;
    let meta = tokio::fs::metadata(&req.output_path)
        .await
        .map_err(|err| JobError::from_io(err, &req.output_path))?;
    Ok(PdfToolkitOpResult {
        operation: "merge".into(),
        output_path: req.output_path,
        output_bytes: meta.len(),
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

pub async fn pdf_split(req: PdfSplitRequest) -> Result<PdfToolkitOpResult, JobError> {
    let started = Instant::now();
    let qpdf = require_qpdf(req.custom_qpdf_path.as_deref())?;
    ensure_parent_dir(&req.output_path).await?;
    let args = build_qpdf_split_args(&req.input_path, &req.page_range, &req.output_path)?;
    run_tool_command(&qpdf, &args, None).await?;
    let meta = tokio::fs::metadata(&req.output_path)
        .await
        .map_err(|err| JobError::from_io(err, &req.output_path))?;
    Ok(PdfToolkitOpResult {
        operation: "split".into(),
        output_path: req.output_path,
        output_bytes: meta.len(),
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

pub async fn pdf_rotate(req: PdfRotateRequest) -> Result<PdfToolkitOpResult, JobError> {
    let started = Instant::now();
    let qpdf = require_qpdf(req.custom_qpdf_path.as_deref())?;
    ensure_parent_dir(&req.output_path).await?;
    let args =
        build_qpdf_rotate_args(&req.input_path, req.degrees, &req.page_range, &req.output_path)?;
    run_tool_command(&qpdf, &args, None).await?;
    let meta = tokio::fs::metadata(&req.output_path)
        .await
        .map_err(|err| JobError::from_io(err, &req.output_path))?;
    Ok(PdfToolkitOpResult {
        operation: "rotate".into(),
        output_path: req.output_path,
        output_bytes: meta.len(),
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

pub async fn pdf_encrypt(req: PdfEncryptRequest) -> Result<PdfToolkitOpResult, JobError> {
    let started = Instant::now();
    let qpdf = require_qpdf(req.custom_qpdf_path.as_deref())?;
    ensure_parent_dir(&req.output_path).await?;
    let args = build_qpdf_encrypt_args(
        &req.input_path,
        &req.user_password,
        &req.owner_password,
        &req.output_path,
    )?;
    run_tool_command(&qpdf, &args, None).await?;
    let meta = tokio::fs::metadata(&req.output_path)
        .await
        .map_err(|err| JobError::from_io(err, &req.output_path))?;
    Ok(PdfToolkitOpResult {
        operation: "encrypt".into(),
        output_path: req.output_path,
        output_bytes: meta.len(),
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

pub async fn pdf_decrypt(req: PdfDecryptRequest) -> Result<PdfToolkitOpResult, JobError> {
    let started = Instant::now();
    let qpdf = require_qpdf(req.custom_qpdf_path.as_deref())?;
    ensure_parent_dir(&req.output_path).await?;
    let args = build_qpdf_decrypt_args(&req.input_path, &req.password, &req.output_path);
    run_tool_command(&qpdf, &args, None).await?;
    let meta = tokio::fs::metadata(&req.output_path)
        .await
        .map_err(|err| JobError::from_io(err, &req.output_path))?;
    Ok(PdfToolkitOpResult {
        operation: "decrypt".into(),
        output_path: req.output_path,
        output_bytes: meta.len(),
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

pub async fn pdf_linearize(req: PdfLinearizeRequest) -> Result<PdfToolkitOpResult, JobError> {
    let started = Instant::now();
    let qpdf = require_qpdf(req.custom_qpdf_path.as_deref())?;
    ensure_parent_dir(&req.output_path).await?;
    let args = build_qpdf_linearize_args(&req.input_path, &req.output_path);
    run_tool_command(&qpdf, &args, None).await?;
    let meta = tokio::fs::metadata(&req.output_path)
        .await
        .map_err(|err| JobError::from_io(err, &req.output_path))?;
    Ok(PdfToolkitOpResult {
        operation: "linearize".into(),
        output_path: req.output_path,
        output_bytes: meta.len(),
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

/// Mandatory PDF size guardrail:
/// If compressed candidate is `>= input_bytes`, discards the bloated candidate,
/// preserves the original file cleanly to `output_path`, and returns `already_optimal = true`.
pub async fn apply_pdf_size_guardrail(
    job_id: &str,
    input_path: &Path,
    candidate_path: &Path,
    output_path: &Path,
    input_bytes: u64,
    duration_ms: u64,
) -> Result<JobResult, JobError> {
    let candidate_bytes = tokio::fs::metadata(candidate_path)
        .await
        .map_err(|err| JobError::from_io(err, candidate_path.to_string_lossy()))?
        .len();

    if candidate_bytes >= input_bytes {
        let _ = tokio::fs::remove_file(candidate_path).await;
        tokio::fs::copy(input_path, output_path)
            .await
            .map_err(|err| JobError::from_io(err, output_path.to_string_lossy()))?;
        return Ok(JobResult::already_optimal(
            job_id.to_string(),
            input_path.to_string_lossy().into_owned(),
            output_path.to_string_lossy().into_owned(),
            input_bytes,
            duration_ms,
        ));
    }

    if tokio::fs::rename(candidate_path, output_path).await.is_err() {
        tokio::fs::copy(candidate_path, output_path)
            .await
            .map_err(|err| JobError::from_io(err, output_path.to_string_lossy()))?;
        let _ = tokio::fs::remove_file(candidate_path).await;
    }

    Ok(JobResult::from_metrics(
        job_id.to_string(),
        input_path.to_string_lossy().into_owned(),
        output_path.to_string_lossy().into_owned(),
        input_bytes,
        candidate_bytes,
        duration_ms,
    ))
}

/// 2-Layer PDF Compression Engine (QPDF Structural Optimization + pdfcpu Image Optimization)
/// with mandatory size guardrail.
pub struct PdfDocumentEngine;

#[async_trait]
impl ConverterEngine for PdfDocumentEngine {
    fn name(&self) -> &'static str {
        "PdfDocumentEngine(QPDF+pdfcpu)"
    }

    fn supports(&self, category: &str, target_format: &str) -> bool {
        let fmt = target_format
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase();
        category == "doc" && fmt == "pdf"
    }

    fn supports_request(&self, request: &JobRequest) -> bool {
        let ext = Path::new(&request.input_path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        self.supports(&request.category, &request.target_format) && ext == "pdf"
    }

    fn preferred_pool(&self) -> WorkerPoolKind {
        WorkerPoolKind::Cpu
    }

    async fn convert(
        &self,
        request: &JobRequest,
        on_progress: &Channel<JobProgressEvent>,
        cancel: CancellationToken,
    ) -> Result<JobResult, JobError> {
        let started = Instant::now();
        let input_path = Path::new(&request.input_path);
        let output_path = Path::new(&request.output_path);

        let input_bytes = tokio::fs::metadata(input_path)
            .await
            .map_err(|err| JobError::from_io(err, &request.input_path))?
            .len();

        let opts: PdfCompressionOptions = request
            .options
            .as_ref()
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();

        let qpdf = require_qpdf(opts.custom_qpdf_path.as_deref())?;
        let pdfcpu =
            resolve_pdf_tool_binary("pdfcpu", "LANCEA_PDFCPU_PATH", opts.custom_pdfcpu_path.as_deref());

        ensure_parent_dir(&request.output_path).await?;

        let temp_layer1 = std::env::temp_dir().join(format!(
            "lancea_pdf_l1_{}.pdf",
            uuid::Uuid::new_v4()
        ));
        let temp_layer2 = std::env::temp_dir().join(format!(
            "lancea_pdf_l2_{}.pdf",
            uuid::Uuid::new_v4()
        ));

        let _ = on_progress.send(JobProgressEvent::Progress {
            job_id: request.job_id.clone(),
            percent: 25.0,
            stage: "Lapis 1: Optimasi struktur & stream objek (QPDF)...".into(),
        });

        let l1_args = build_qpdf_compress_layer1_args(
            &request.input_path,
            &temp_layer1.to_string_lossy(),
            opts.linearize,
        );
        if let Err(err) = run_tool_command(&qpdf, &l1_args, Some(cancel.clone())).await {
            let _ = tokio::fs::remove_file(&temp_layer1).await;
            return Err(err);
        }

        let mut best_candidate = temp_layer1.clone();

        // Layer 2: Internal image & resource optimization via pdfcpu when not lossless-only.
        if !matches!(request.compression_mode, CompressionMode::Lossless) {
            if let Some(pdfcpu_bin) = pdfcpu {
                let _ = on_progress.send(JobProgressEvent::Progress {
                    job_id: request.job_id.clone(),
                    percent: 65.0,
                    stage: format!(
                        "Lapis 2: Optimasi gambar internal & resource (pdfcpu, {} DPI)...",
                        opts.image_dpi.clamp(72, 300)
                    ),
                });

                let l2_args = vec![
                    "optimize".to_string(),
                    temp_layer1.to_string_lossy().into_owned(),
                    temp_layer2.to_string_lossy().into_owned(),
                ];
                if run_tool_command(&pdfcpu_bin, &l2_args, Some(cancel.clone()))
                    .await
                    .is_ok()
                {
                    let l1_len = tokio::fs::metadata(&temp_layer1)
                        .await
                        .map(|m| m.len())
                        .unwrap_or(u64::MAX);
                    let l2_len = tokio::fs::metadata(&temp_layer2)
                        .await
                        .map(|m| m.len())
                        .unwrap_or(u64::MAX);
                    if l2_len < l1_len {
                        let _ = tokio::fs::remove_file(&temp_layer1).await;
                        best_candidate = temp_layer2.clone();
                    } else {
                        let _ = tokio::fs::remove_file(&temp_layer2).await;
                    }
                } else {
                    let _ = tokio::fs::remove_file(&temp_layer2).await;
                }
            }
        }

        let _ = on_progress.send(JobProgressEvent::Progress {
            job_id: request.job_id.clone(),
            percent: 92.0,
            stage: "Memeriksa guardrail ukuran PDF...".into(),
        });

        apply_pdf_size_guardrail(
            &request.job_id,
            input_path,
            &best_candidate,
            output_path,
            input_bytes,
            started.elapsed().as_millis() as u64,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_qpdf_structure_toolkit_args() {
        let merge = build_qpdf_merge_args(&["a.pdf".into(), "b.pdf".into()], "merged.pdf")
            .expect("merge args");
        assert!(merge.starts_with(&["--empty".to_string(), "--pages".to_string()]));
        assert_eq!(merge.last().map(String::as_str), Some("merged.pdf"));

        let split = build_qpdf_split_args("doc.pdf", "1-3,5", "part.pdf").expect("split args");
        assert!(split.contains(&"1-3,5".to_string()));

        let rot = build_qpdf_rotate_args("doc.pdf", 90, "2-4", "rot.pdf").expect("rotate args");
        assert!(rot.contains(&"--rotate=+90:2-4".to_string()));
        assert!(build_qpdf_rotate_args("doc.pdf", 45, "1-z", "rot.pdf").is_err());

        let enc =
            build_qpdf_encrypt_args("doc.pdf", "u123", "o456", "enc.pdf").expect("encrypt args");
        assert!(enc.windows(4).any(|w| w == ["--encrypt", "u123", "o456", "256"]));

        let dec = build_qpdf_decrypt_args("enc.pdf", "u123", "dec.pdf");
        assert!(dec.contains(&"--decrypt".to_string()));

        let lin = build_qpdf_linearize_args("doc.pdf", "fast.pdf");
        assert_eq!(lin[0], "--linearize");
    }

    #[tokio::test]
    async fn pdf_size_guardrail_preserves_original_when_candidate_is_larger() {
        let dir = std::env::temp_dir();
        let uid = uuid::Uuid::new_v4();
        let orig = dir.join(format!("lancea_pdf_orig_{uid}.pdf"));
        let bloated = dir.join(format!("lancea_pdf_bloated_{uid}.pdf"));
        let out = dir.join(format!("lancea_pdf_out_{uid}.pdf"));

        let orig_bytes = b"%PDF-1.7\n1 0 obj<<>>endobj\n%%EOF";
        let bloated_bytes = vec![b'A'; orig_bytes.len() + 256];

        tokio::fs::write(&orig, orig_bytes).await.expect("write orig");
        tokio::fs::write(&bloated, &bloated_bytes)
            .await
            .expect("write bloated");

        let res = apply_pdf_size_guardrail(
            "job-1",
            &orig,
            &bloated,
            &out,
            orig_bytes.len() as u64,
            12,
        )
        .await
        .expect("guardrail should succeed");

        assert!(res.already_optimal);
        assert_eq!(res.output_bytes, orig_bytes.len() as u64);
        assert_eq!(res.saved_bytes, 0);
        assert!(!bloated.exists());
        assert_eq!(tokio::fs::read(&out).await.expect("read out"), orig_bytes);

        let _ = tokio::fs::remove_file(&orig).await;
        let _ = tokio::fs::remove_file(&out).await;
    }
}
