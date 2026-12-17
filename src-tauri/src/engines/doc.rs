use crate::core::job::{
    ConverterEngine, JobError, JobProgressEvent, JobRequest, JobResult, WorkerPoolKind,
};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tokio::process::Command;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

pub const WORD_INPUTS: &[&str] = &["docx", "doc", "odt", "rtf", "txt", "html", "htm", "pdf", "md"];
pub const WORD_OUTPUTS: &[&str] = &["pdf", "docx", "odt", "rtf", "txt", "html", "epub"];

pub const SPREADSHEET_INPUTS: &[&str] = &["xlsx", "xls", "ods", "csv", "tsv"];
pub const SPREADSHEET_OUTPUTS: &[&str] = &["pdf", "xlsx", "ods", "csv"];

pub const PRESENTATION_INPUTS: &[&str] = &["pptx", "ppt", "odp"];
pub const PRESENTATION_OUTPUTS: &[&str] = &["pdf", "png", "jpg", "webp"];

pub const METRIC_COMPATIBLE_FONTS: &[(&str, &str)] = &[
    ("Carlito", "Calibri metric-compatible"),
    ("Caladea", "Cambria metric-compatible"),
    ("Liberation", "Arial/Times/Courier metric-compatible"),
];

const DEFAULT_LIBREOFFICE_TIMEOUT_SECS: u64 = 120;
const DEFAULT_TYPST_TIMEOUT_SECS: u64 = 60;
const DEFAULT_SIDECAR_TIMEOUT_SECS: u64 = 180;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocJobOptions {
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
    #[serde(default)]
    pub portable_libreoffice_path: Option<String>,
    #[serde(default = "default_slide_dpi")]
    pub slide_dpi: u32,
}

fn default_timeout_secs() -> u64 {
    DEFAULT_LIBREOFFICE_TIMEOUT_SECS
}

fn default_slide_dpi() -> u32 {
    150
}

impl Default for DocJobOptions {
    fn default() -> Self {
        Self {
            timeout_secs: default_timeout_secs(),
            portable_libreoffice_path: None,
            slide_dpi: default_slide_dpi(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontCheckResult {
    pub installed: Vec<String>,
    pub missing: Vec<String>,
    pub all_present: bool,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocEnvironmentStatus {
    pub libreoffice_path: Option<String>,
    pub typst_path: Option<String>,
    pub pdfium_available: bool,
    pub table_sidecar_available: bool,
    pub table_sidecar_backends: Vec<String>,
    pub fonts: FontCheckResult,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum TableExtractorBackend {
    #[default]
    Pdfplumber,
    Docling,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableExtractRequest {
    pub input_path: String,
    pub output_path: String,
    pub format: String, // "xlsx" | "csv"
    #[serde(default)]
    pub backend: TableExtractorBackend,
    #[serde(default)]
    pub pages: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableExtractResult {
    pub input_path: String,
    pub output_path: String,
    pub backend: TableExtractorBackend,
    pub format: String,
    pub output_bytes: u64,
    pub duration_ms: u64,
}

/// Formats a filesystem path into a valid `file:///...` URI for LibreOffice `-env:UserInstallation`.
pub fn format_file_uri(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let normalized = raw.trim_start_matches('/');
    format!("file:///{normalized}")
}

/// Builds isolated LibreOffice Headless CLI arguments with mandatory production safeguards:
/// - Unique per-process `-env:UserInstallation=file:///...`
/// - `--infilter=writer_pdf_import` when converting `.pdf` -> `.docx`
pub fn build_libreoffice_args(
    input_path: &Path,
    out_dir: &Path,
    input_ext: &str,
    target_ext: &str,
    profile_dir: &Path,
) -> Vec<String> {
    let mut args = vec![
        "--headless".to_string(),
        "--nologo".to_string(),
        "--nodefault".to_string(),
        "--nofirststartwizard".to_string(),
        "--norestore".to_string(),
        format!("-env:UserInstallation={}", format_file_uri(profile_dir)),
    ];

    if input_ext.eq_ignore_ascii_case("pdf") && target_ext.eq_ignore_ascii_case("docx") {
        args.push("--infilter=writer_pdf_import".to_string());
    }

    let convert_spec = match target_ext.to_ascii_lowercase().as_str() {
        "docx" => "docx",
        "odt" => "odt",
        "rtf" => "rtf",
        "txt" => "txt:Text (encoded):UTF8",
        "html" => "html",
        "epub" => "epub",
        "xlsx" => "xlsx",
        "ods" => "ods",
        "csv" => "csv",
        _ => "pdf",
    };

    args.push("--convert-to".to_string());
    args.push(convert_spec.to_string());
    args.push("--outdir".to_string());
    args.push(out_dir.display().to_string());
    args.push(input_path.display().to_string());
    args
}

/// Detects local or portable LibreOffice `soffice` binary.
pub fn detect_libreoffice_binary(portable_override: Option<&Path>) -> Option<PathBuf> {
    if let Some(custom) = portable_override {
        if custom.is_file() {
            return Some(custom.to_path_buf());
        }
    }

    let candidates: &[&str] = if cfg!(target_os = "windows") {
        &[
            r"C:\Program Files\LibreOffice\program\soffice.exe",
            r"C:\Program Files (x86)\LibreOffice\program\soffice.exe",
        ]
    } else if cfg!(target_os = "macos") {
        &["/Applications/LibreOffice.app/Contents/MacOS/soffice"]
    } else {
        &["/usr/bin/soffice", "/usr/local/bin/soffice", "/snap/bin/libreoffice"]
    };

    for path in candidates {
        let p = PathBuf::from(path);
        if p.is_file() {
            return Some(p);
        }
    }

    which_in_path(if cfg!(target_os = "windows") {
        "soffice.exe"
    } else {
        "soffice"
    })
}

/// Detects native Typst (Apache-2.0) binary in PATH or sidecar directory.
pub fn detect_typst_binary() -> Option<PathBuf> {
    which_in_path(if cfg!(target_os = "windows") {
        "typst.exe"
    } else {
        "typst"
    })
}

fn which_in_path(binary_name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(binary_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Checks OS font directories for metric-compatible Office replacement fonts
/// (Carlito for Calibri, Caladea for Cambria, Liberation for Arial/Times/Courier).
pub fn check_metric_fonts() -> FontCheckResult {
    let mut font_dirs: Vec<PathBuf> = Vec::new();
    if cfg!(target_os = "windows") {
        font_dirs.push(PathBuf::from(r"C:\Windows\Fonts"));
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            font_dirs.push(PathBuf::from(local_app).join("Microsoft/Windows/Fonts"));
        }
    } else if cfg!(target_os = "macos") {
        font_dirs.push(PathBuf::from("/Library/Fonts"));
        if let Ok(home) = std::env::var("HOME") {
            font_dirs.push(PathBuf::from(home).join("Library/Fonts"));
        }
    } else {
        font_dirs.push(PathBuf::from("/usr/share/fonts"));
        font_dirs.push(PathBuf::from("/usr/local/share/fonts"));
        if let Ok(home) = std::env::var("HOME") {
            font_dirs.push(PathBuf::from(home).join(".local/share/fonts"));
        }
    }

    let mut discovered_names: Vec<String> = Vec::new();
    for dir in font_dirs {
        collect_font_filenames(&dir, 3, &mut discovered_names);
    }

    let mut installed = Vec::new();
    let mut missing = Vec::new();

    for (family, _) in METRIC_COMPATIBLE_FONTS {
        let needle = family.to_ascii_lowercase();
        if discovered_names.iter().any(|name| name.contains(&needle)) {
            installed.push((*family).to_string());
        } else {
            missing.push((*family).to_string());
        }
    }

    let all_present = missing.is_empty();
    let warning = if all_present {
        None
    } else {
        Some(format!(
            "Font metrik-kompatibel belum terpasang ({}). Layout DOCX/PPTX -> PDF dapat sedikit bergeser; disarankan memasang Carlito, Caladea, dan Liberation.",
            missing.join(", ")
        ))
    };

    FontCheckResult {
        installed,
        missing,
        all_present,
        warning,
    }
}

fn collect_font_filenames(dir: &Path, max_depth: usize, out: &mut Vec<String>) {
    if max_depth == 0 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_font_filenames(&path, max_depth - 1, out);
        } else if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".ttf") || lower.ends_with(".otf") || lower.ends_with(".ttc") {
                out.push(lower);
            }
        }
    }
}

/// Inspects local document runtime capabilities (LibreOffice, Typst, PDFium, MIT table sidecars, fonts).
pub fn inspect_doc_environment(portable_override: Option<&Path>) -> DocEnvironmentStatus {
    let libreoffice_path =
        detect_libreoffice_binary(portable_override).map(|p| p.display().to_string());
    let typst_path = detect_typst_binary().map(|p| p.display().to_string());
    let pdfium_available = detect_pdfium_or_renderer().is_some();
    let table_sidecar_backends = detect_table_sidecars();
    let table_sidecar_available = !table_sidecar_backends.is_empty();
    let fonts = check_metric_fonts();

    DocEnvironmentStatus {
        libreoffice_path,
        typst_path,
        pdfium_available,
        table_sidecar_available,
        table_sidecar_backends,
        fonts,
    }
}

fn detect_pdfium_or_renderer() -> Option<PathBuf> {
    let candidates = if cfg!(target_os = "windows") {
        &["pdfium.dll", "pdftoppm.exe"][..]
    } else if cfg!(target_os = "macos") {
        &["libpdfium.dylib", "pdftoppm"][..]
    } else {
        &["libpdfium.so", "pdftoppm"][..]
    };

    for name in candidates {
        if let Some(found) = which_in_path(name) {
            return Some(found);
        }
    }
    None
}

fn detect_table_sidecars() -> Vec<String> {
    let mut available = Vec::new();
    let sidecar_name = if cfg!(target_os = "windows") {
        "lancea-table-extractor.exe"
    } else {
        "lancea-table-extractor"
    };
    if which_in_path(sidecar_name).is_some() {
        available.push("pdfplumber".to_string());
        available.push("docling".to_string());
        return available;
    }
    if which_in_path("docling").is_some() || which_in_path("docling.exe").is_some() {
        available.push("docling".to_string());
    }
    if which_in_path("pdfplumber").is_some() || which_in_path("pdfplumber.exe").is_some() {
        available.push("pdfplumber".to_string());
    }
    available
}

/// Runs an external process with strict timeout + explicit `kill()` on hang or user cancellation.
pub async fn run_process_with_timeout(
    binary: &Path,
    args: &[String],
    timeout: Duration,
    cancel: &CancellationToken,
    label: &str,
) -> Result<(i32, String, String), JobError> {
    let mut cmd = Command::new(binary);
    cmd.args(args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd.spawn().map_err(|err| JobError::EngineFailure {
        detail: format!("Failed to spawn {label} ({}): {err}", binary.display()),
    })?;

    let status = tokio::select! {
        _ = cancel.cancelled() => {
            let _ = child.kill().await;
            return Err(JobError::Cancelled);
        }
        _ = tokio::time::sleep(timeout) => {
            let _ = child.kill().await;
            return Err(JobError::EngineFailure {
                detail: format!("{label} timed out after {}s and was terminated", timeout.as_secs()),
            });
        }
        res = child.wait() => {
            res.map_err(|err| JobError::EngineFailure {
                detail: format!("{label} wait error: {err}"),
            })?
        }
    };

    let code = status.code().unwrap_or(-1);
    let mut stdout_str = String::new();
    let mut stderr_str = String::new();

    if let Some(mut out) = child.stdout.take() {
        let mut buf = Vec::new();
        let _ = tokio::io::AsyncReadExt::read_to_end(&mut out, &mut buf).await;
        stdout_str = String::from_utf8_lossy(&buf).into_owned();
    }
    if let Some(mut err_stream) = child.stderr.take() {
        let mut buf = Vec::new();
        let _ = tokio::io::AsyncReadExt::read_to_end(&mut err_stream, &mut buf).await;
        stderr_str = String::from_utf8_lossy(&buf).into_owned();
    }

    Ok((code, stdout_str, stderr_str))
}

/// Converts Markdown text into clean Typst (Apache-2.0) source markup without Pandoc.
pub fn markdown_to_typst_source(markdown: &str, doc_title: &str) -> String {
    let mut out = String::with_capacity(markdown.len() + 512);
    out.push_str("#set page(paper: \"a4\", margin: (x: 2.2cm, y: 2.2cm))\n");
    out.push_str("#set text(size: 10.5pt, lang: \"id\")\n");
    out.push_str("#set par(justify: false, leading: 0.65em)\n");
    out.push_str(&format!(
        "#set document(title: \"{}\")\n\n",
        escape_typst_string(doc_title)
    ));

    let mut in_code_block = false;
    let mut code_lang = String::new();

    for line in markdown.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("```") {
            if !in_code_block {
                in_code_block = true;
                code_lang = rest.trim().to_string();
                out.push_str(&format!("```{code_lang}\n"));
            } else {
                in_code_block = false;
                out.push_str("```\n\n");
            }
            continue;
        }

        if in_code_block {
            out.push_str(line);
            out.push('\n');
            continue;
        }

        if trimmed.is_empty() {
            out.push('\n');
        } else if let Some(h) = trimmed.strip_prefix("#### ") {
            out.push_str(&format!("==== {}\n\n", convert_inline_md_to_typst(h)));
        } else if let Some(h) = trimmed.strip_prefix("### ") {
            out.push_str(&format!("=== {}\n\n", convert_inline_md_to_typst(h)));
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            out.push_str(&format!("== {}\n\n", convert_inline_md_to_typst(h)));
        } else if let Some(h) = trimmed.strip_prefix("# ") {
            out.push_str(&format!("= {}\n\n", convert_inline_md_to_typst(h)));
        } else if trimmed == "---" || trimmed == "***" {
            out.push_str("#line(length: 100%, stroke: 0.5pt + luma(180))\n\n");
        } else if let Some(q) = trimmed.strip_prefix("> ") {
            out.push_str(&format!(
                "#block(inset: (left: 10pt), stroke: (left: 2pt + luma(150)))[{}]\n\n",
                convert_inline_md_to_typst(q)
            ));
        } else if let Some(item) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
            out.push_str(&format!("- {}\n", convert_inline_md_to_typst(item)));
        } else {
            out.push_str(&convert_inline_md_to_typst(line));
            out.push('\n');
        }
    }

    if in_code_block {
        out.push_str("```\n");
    }

    out
}

fn escape_typst_string(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn convert_inline_md_to_typst(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let mut in_code = false;

    while i < chars.len() {
        let c = chars[i];
        if c == '`' {
            in_code = !in_code;
            out.push('`');
            i += 1;
            continue;
        }
        if in_code {
            out.push(c);
            i += 1;
            continue;
        }
        if c == '*' && i + 1 < chars.len() && chars[i + 1] == '*' {
            out.push('*');
            i += 2;
            continue;
        }
        match c {
            '#' | '$' | '@' | '<' | '>' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
        i += 1;
    }
    out
}

/// Executes optional MIT PDF Table Extractor sidecar (`pdfplumber` / `docling`) -> `.xlsx`/`.csv`.
pub async fn extract_pdf_tables(
    request: TableExtractRequest,
) -> Result<TableExtractResult, JobError> {
    let started_at = Instant::now();
    let input_path = Path::new(&request.input_path);
    if !input_path.is_file() {
        return Err(JobError::InputNotFound {
            path: request.input_path.clone(),
        });
    }

    let fmt = request.format.to_ascii_lowercase();
    if fmt != "xlsx" && fmt != "csv" {
        return Err(JobError::UnsupportedFormat { format: fmt });
    }

    let sidecar_name = if cfg!(target_os = "windows") {
        "lancea-table-extractor.exe"
    } else {
        "lancea-table-extractor"
    };

    let sidecar_bin = which_in_path(sidecar_name).ok_or_else(|| JobError::EngineFailure {
        detail: format!(
            "Plugin sidecar opsional '{}' ({:?}, MIT) belum terpasang di PATH. Pasang sidecar pdfplumber/docling untuk ekstraksi tabel PDF -> {}.",
            sidecar_name,
            request.backend,
            fmt.to_uppercase()
        ),
    })?;

    let backend_arg = match request.backend {
        TableExtractorBackend::Pdfplumber => "pdfplumber",
        TableExtractorBackend::Docling => "docling",
    };

    let mut args = vec![
        "--input".to_string(),
        request.input_path.clone(),
        "--output".to_string(),
        request.output_path.clone(),
        "--format".to_string(),
        fmt.clone(),
        "--backend".to_string(),
        backend_arg.to_string(),
    ];
    if let Some(pages) = &request.pages {
        if !pages.trim().is_empty() {
            args.push("--pages".to_string());
            args.push(pages.trim().to_string());
        }
    }

    let cancel = CancellationToken::new();
    let (code, _, stderr) = run_process_with_timeout(
        &sidecar_bin,
        &args,
        Duration::from_secs(DEFAULT_SIDECAR_TIMEOUT_SECS),
        &cancel,
        "Table extractor sidecar",
    )
    .await?;

    if code != 0 {
        return Err(JobError::EngineFailure {
            detail: format!("Table extractor exited with code {code}: {stderr}"),
        });
    }

    let out_meta = tokio::fs::metadata(&request.output_path)
        .await
        .map_err(|err| JobError::from_io(err, request.output_path.clone()))?;
    if out_meta.len() == 0 {
        return Err(JobError::EngineFailure {
            detail: "Table extractor finished without producing non-empty output file".into(),
        });
    }

    Ok(TableExtractResult {
        input_path: request.input_path,
        output_path: request.output_path,
        backend: request.backend,
        format: fmt,
        output_bytes: out_meta.len(),
        duration_ms: started_at.elapsed().as_millis() as u64,
    })
}

/// Unified Document Engine:
/// - Markdown -> PDF natively via Typst (Apache-2.0)
/// - Word, Spreadsheet & Presentation via LibreOffice Headless (isolated profile + timeout + output check)
/// - Presentation Slides -> PNG/JPG/WebP via LibreOffice -> PDF -> PDFium/renderer
pub struct OfficeDocEngine;

impl OfficeDocEngine {
    async fn convert_markdown_typst(
        request: &JobRequest,
        input_bytes: u64,
        on_progress: &Channel<JobProgressEvent>,
        cancel: &CancellationToken,
        started_at: Instant,
    ) -> Result<JobResult, JobError> {
        let typst_bin = detect_typst_binary().ok_or_else(|| JobError::EngineFailure {
            detail: "Typst (Apache-2.0) binary tidak ditemukan di PATH. Pasang `typst` untuk konversi Markdown -> PDF native.".into(),
        })?;

        let md_text = tokio::fs::read_to_string(&request.input_path)
            .await
            .map_err(|err| JobError::from_io(err, request.input_path.clone()))?;

        let _ = on_progress.send(JobProgressEvent::Progress {
            job_id: request.job_id.clone(),
            percent: 25.0,
            stage: "Menyusun dokumen Typst (Apache-2.0)".into(),
        });

        let title = Path::new(&request.input_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Document");
        let typst_source = markdown_to_typst_source(&md_text, title);

        let work_dir = std::env::temp_dir().join(format!("lancea-typst-{}", Uuid::new_v4()));
        tokio::fs::create_dir_all(&work_dir)
            .await
            .map_err(|err| JobError::from_io(err, work_dir.display().to_string()))?;

        let typ_file = work_dir.join("document.typ");
        let tmp_pdf = work_dir.join("output.pdf");
        tokio::fs::write(&typ_file, typst_source)
            .await
            .map_err(|err| JobError::from_io(err, typ_file.display().to_string()))?;

        let _ = on_progress.send(JobProgressEvent::Progress {
            job_id: request.job_id.clone(),
            percent: 60.0,
            stage: "Kompilasi PDF via Typst".into(),
        });

        let args = vec![
            "compile".to_string(),
            typ_file.display().to_string(),
            tmp_pdf.display().to_string(),
        ];

        let run_res = run_process_with_timeout(
            &typst_bin,
            &args,
            Duration::from_secs(DEFAULT_TYPST_TIMEOUT_SECS),
            cancel,
            "Typst",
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
                detail: format!("Typst compile failed (exit {code}): {stderr}"),
            });
        }

        let pdf_meta = tokio::fs::metadata(&tmp_pdf).await.map_err(|err| {
            let _ = std::fs::remove_dir_all(&work_dir);
            JobError::from_io(err, tmp_pdf.display().to_string())
        })?;

        if pdf_meta.len() == 0 {
            let _ = tokio::fs::remove_dir_all(&work_dir).await;
            return Err(JobError::EngineFailure {
                detail: "Typst produced an empty PDF file".into(),
            });
        }

        if let Some(parent) = Path::new(&request.output_path).parent() {
            if !parent.as_os_str().is_empty() {
                tokio::fs::create_dir_all(parent)
                    .await
                    .map_err(|err| JobError::from_io(err, parent.display().to_string()))?;
            }
        }

        tokio::fs::copy(&tmp_pdf, &request.output_path)
            .await
            .map_err(|err| JobError::from_io(err, request.output_path.clone()))?;
        let _ = tokio::fs::remove_dir_all(&work_dir).await;

        let _ = on_progress.send(JobProgressEvent::Progress {
            job_id: request.job_id.clone(),
            percent: 100.0,
            stage: "Selesai".into(),
        });

        Ok(JobResult::from_metrics(
            request.job_id.clone(),
            request.input_path.clone(),
            request.output_path.clone(),
            input_bytes,
            pdf_meta.len(),
            started_at.elapsed().as_millis() as u64,
        ))
    }

    async fn convert_via_libreoffice(
        request: &JobRequest,
        input_ext: &str,
        target_ext: &str,
        input_bytes: u64,
        options: &DocJobOptions,
        on_progress: &Channel<JobProgressEvent>,
        cancel: &CancellationToken,
        started_at: Instant,
    ) -> Result<JobResult, JobError> {
        let override_path = options.portable_libreoffice_path.as_deref().map(Path::new);
        let soffice_bin = detect_libreoffice_binary(override_path).ok_or_else(|| {
            JobError::EngineFailure {
                detail: "LibreOffice Headless tidak ditemukan. Pasang LibreOffice lokal atau atur path paket portabel.".into(),
            }
        })?;

        let run_id = Uuid::new_v4();
        let profile_dir = std::env::temp_dir().join(format!("lancea-lo-profile-{run_id}"));
        let out_dir = std::env::temp_dir().join(format!("lancea-lo-out-{run_id}"));

        tokio::fs::create_dir_all(&profile_dir)
            .await
            .map_err(|err| JobError::from_io(err, profile_dir.display().to_string()))?;
        tokio::fs::create_dir_all(&out_dir)
            .await
            .map_err(|err| JobError::from_io(err, out_dir.display().to_string()))?;

        // Presentation -> image exports to PDF first, then renders slide pages via PDFium/renderer.
        let is_slide_image = PRESENTATION_INPUTS.contains(&input_ext)
            && matches!(target_ext, "png" | "jpg" | "webp");
        let lo_target = if is_slide_image { "pdf" } else { target_ext };

        let _ = on_progress.send(JobProgressEvent::Progress {
            job_id: request.job_id.clone(),
            percent: 25.0,
            stage: format!("LibreOffice Headless -> {}", lo_target.to_uppercase()),
        });

        let args = build_libreoffice_args(
            Path::new(&request.input_path),
            &out_dir,
            input_ext,
            lo_target,
            &profile_dir,
        );

        let timeout = Duration::from_secs(options.timeout_secs.clamp(15, 600));
        let run_result =
            run_process_with_timeout(&soffice_bin, &args, timeout, cancel, "LibreOffice").await;

        let (code, _, stderr) = match run_result {
            Ok(v) => v,
            Err(err) => {
                let _ = tokio::fs::remove_dir_all(&profile_dir).await;
                let _ = tokio::fs::remove_dir_all(&out_dir).await;
                return Err(err);
            }
        };

        // Explicit output existence & non-empty verification (never trust exit code alone).
        let input_stem = Path::new(&request.input_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("output");
        let expected_out = out_dir.join(format!("{input_stem}.{lo_target}"));

        let produced_meta = match tokio::fs::metadata(&expected_out).await {
            Ok(meta) if meta.is_file() && meta.len() > 0 => meta,
            _ => {
                let _ = tokio::fs::remove_dir_all(&profile_dir).await;
                let _ = tokio::fs::remove_dir_all(&out_dir).await;
                return Err(JobError::EngineFailure {
                    detail: format!(
                        "LibreOffice gagal menghasilkan file output '{}' (exit {code}): {stderr}",
                        expected_out.display()
                    ),
                });
            }
        };

        if let Some(parent) = Path::new(&request.output_path).parent() {
            if !parent.as_os_str().is_empty() {
                tokio::fs::create_dir_all(parent)
                    .await
                    .map_err(|err| JobError::from_io(err, parent.display().to_string()))?;
            }
        }

        let final_bytes = if is_slide_image {
            let _ = on_progress.send(JobProgressEvent::Progress {
                job_id: request.job_id.clone(),
                percent: 70.0,
                stage: format!("Merender slide PDF -> {}", target_ext.to_uppercase()),
            });
            let rendered = render_pdf_first_slide_to_image(
                &expected_out,
                Path::new(&request.output_path),
                target_ext,
                options.slide_dpi,
                cancel,
            )
            .await;

            let _ = tokio::fs::remove_dir_all(&profile_dir).await;
            let _ = tokio::fs::remove_dir_all(&out_dir).await;
            rendered?
        } else {
            tokio::fs::copy(&expected_out, &request.output_path)
                .await
                .map_err(|err| JobError::from_io(err, request.output_path.clone()))?;
            let _ = tokio::fs::remove_dir_all(&profile_dir).await;
            let _ = tokio::fs::remove_dir_all(&out_dir).await;
            produced_meta.len()
        };

        let _ = on_progress.send(JobProgressEvent::Progress {
            job_id: request.job_id.clone(),
            percent: 100.0,
            stage: "Selesai".into(),
        });

        Ok(JobResult::from_metrics(
            request.job_id.clone(),
            request.input_path.clone(),
            request.output_path.clone(),
            input_bytes,
            final_bytes,
            started_at.elapsed().as_millis() as u64,
        ))
    }
}

async fn render_pdf_first_slide_to_image(
    pdf_path: &Path,
    output_path: &Path,
    target_ext: &str,
    dpi: u32,
    cancel: &CancellationToken,
) -> Result<u64, JobError> {
    let renderer = which_in_path(if cfg!(target_os = "windows") {
        "pdftoppm.exe"
    } else {
        "pdftoppm"
    })
    .ok_or_else(|| JobError::EngineFailure {
        detail: "PDF slide rasterizer (PDFium/pdftoppm) tidak ditemukan di PATH untuk konversi slide -> gambar.".into(),
    })?;

    let prefix = std::env::temp_dir().join(format!("lancea-slide-{}", Uuid::new_v4()));
    let fmt_flag = if target_ext == "jpg" { "-jpeg" } else { "-png" };
    let args = vec![
        fmt_flag.to_string(),
        "-r".to_string(),
        dpi.clamp(72, 300).to_string(),
        "-singlefile".to_string(),
        pdf_path.display().to_string(),
        prefix.display().to_string(),
    ];

    let (code, _, stderr) = run_process_with_timeout(
        &renderer,
        &args,
        Duration::from_secs(60),
        cancel,
        "PDF slide renderer",
    )
    .await?;

    if code != 0 {
        return Err(JobError::EngineFailure {
            detail: format!("Slide renderer exited with code {code}: {stderr}"),
        });
    }

    let rendered_ext = if target_ext == "jpg" { "jpg" } else { "png" };
    let rendered_path = PathBuf::from(format!("{}.{rendered_ext}", prefix.display()));
    let meta = tokio::fs::metadata(&rendered_path)
        .await
        .map_err(|err| JobError::from_io(err, rendered_path.display().to_string()))?;

    tokio::fs::copy(&rendered_path, output_path)
        .await
        .map_err(|err| JobError::from_io(err, output_path.display().to_string()))?;
    let _ = tokio::fs::remove_file(&rendered_path).await;

    Ok(meta.len())
}

#[async_trait]
impl ConverterEngine for OfficeDocEngine {
    fn name(&self) -> &'static str {
        "office-libreoffice-typst"
    }

    fn supports(&self, category: &str, target_format: &str) -> bool {
        if category != "doc" {
            return false;
        }
        let target = target_format.to_ascii_lowercase();
        WORD_OUTPUTS.contains(&target.as_str())
            || SPREADSHEET_OUTPUTS.contains(&target.as_str())
            || PRESENTATION_OUTPUTS.contains(&target.as_str())
    }

    fn supports_request(&self, request: &JobRequest) -> bool {
        if request.category != "doc" {
            return false;
        }
        let input_ext = Path::new(&request.input_path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let target_ext = request.target_format.to_ascii_lowercase();

        (WORD_INPUTS.contains(&input_ext.as_str()) && WORD_OUTPUTS.contains(&target_ext.as_str()))
            || (SPREADSHEET_INPUTS.contains(&input_ext.as_str())
                && SPREADSHEET_OUTPUTS.contains(&target_ext.as_str()))
            || (PRESENTATION_INPUTS.contains(&input_ext.as_str())
                && PRESENTATION_OUTPUTS.contains(&target_ext.as_str()))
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
        let started_at = Instant::now();
        let input_path = Path::new(&request.input_path);
        let input_ext = input_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let target_ext = request.target_format.to_ascii_lowercase();

        let input_bytes = tokio::fs::metadata(input_path)
            .await
            .map_err(|err| JobError::from_io(err, request.input_path.clone()))?
            .len();

        // Native Markdown -> PDF via Typst (Apache-2.0)
        if input_ext == "md" && target_ext == "pdf" {
            return Self::convert_markdown_typst(
                request,
                input_bytes,
                on_progress,
                &cancel,
                started_at,
            )
            .await;
        }

        let options: DocJobOptions = request
            .options
            .clone()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();

        Self::convert_via_libreoffice(
            request,
            &input_ext,
            &target_ext,
            input_bytes,
            &options,
            on_progress,
            &cancel,
            started_at,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::job::CompressionMode;

    #[test]
    fn libreoffice_args_isolate_user_installation_and_add_pdf_infilter() {
        let p1 = Path::new(r"C:\Temp\lancea-lo-1");
        let p2 = Path::new(r"C:\Temp\lancea-lo-2");
        let args1 = build_libreoffice_args(
            Path::new(r"D:\Docs\report.pdf"),
            Path::new(r"D:\Out"),
            "pdf",
            "docx",
            p1,
        );
        let args2 = build_libreoffice_args(
            Path::new(r"D:\Docs\report.pdf"),
            Path::new(r"D:\Out"),
            "pdf",
            "docx",
            p2,
        );

        let env1 = args1
            .iter()
            .find(|a| a.starts_with("-env:UserInstallation=file:///"))
            .expect("must pass -env:UserInstallation");
        let env2 = args2
            .iter()
            .find(|a| a.starts_with("-env:UserInstallation=file:///"))
            .expect("must pass -env:UserInstallation");

        assert_ne!(env1, env2, "each LibreOffice process must have a unique profile");
        assert!(
            args1.iter().any(|a| a == "--infilter=writer_pdf_import"),
            "PDF -> DOCX must include --infilter=writer_pdf_import"
        );
    }

    #[test]
    fn markdown_to_typst_converts_structure_cleanly() {
        let md = "# Judul Utama\n\nParagraf **tebal** dengan `kode` dan $100.\n\n- Poin 1\n- Poin 2\n";
        let typ = markdown_to_typst_source(md, "Laporan");
        assert!(typ.contains("= Judul Utama"));
        assert!(typ.contains("\\$100"));
        assert!(typ.contains("- Poin 1"));
        assert!(typ.contains("`kode`"));
    }

    #[test]
    fn routes_word_spreadsheet_presentation_and_markdown() {
        let engine = OfficeDocEngine;
        let mk = |input: &str, target: &str| JobRequest {
            job_id: "doc-1".into(),
            input_path: input.into(),
            output_path: format!("out.{target}"),
            category: "doc".into(),
            target_format: target.into(),
            compression_mode: CompressionMode::Lossless,
            pool: WorkerPoolKind::Cpu,
            options: None,
        };

        assert!(engine.supports_request(&mk("notes.md", "pdf")));
        assert!(engine.supports_request(&mk("paper.docx", "epub")));
        assert!(engine.supports_request(&mk("scan.pdf", "docx")));
        assert!(engine.supports_request(&mk("budget.xlsx", "csv")));
        assert!(engine.supports_request(&mk("deck.pptx", "png")));
        assert!(!engine.supports_request(&mk("budget.xlsx", "epub")));
    }

    #[tokio::test]
    async fn timeout_handler_terminates_hanging_process() {
        let cancel = CancellationToken::new();
        let (bin, args): (&str, Vec<String>) = if cfg!(target_os = "windows") {
            ("cmd", vec!["/C".into(), "ping -n 6 127.0.0.1 > NUL".into()])
        } else {
            ("sleep", vec!["5".into()])
        };

        let result = run_process_with_timeout(
            Path::new(bin),
            &args,
            Duration::from_millis(120),
            &cancel,
            "TimeoutTest",
        )
        .await;

        match result {
            Err(JobError::EngineFailure { detail }) => {
                assert!(detail.contains("timed out"), "unexpected error: {detail}");
            }
            other => panic!("expected timeout EngineFailure, got {other:?}"),
        }
    }
}
