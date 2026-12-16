use crate::core::job::{JobError, JobProgressEvent};
use crate::engines::video::current_target_triple;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tauri::ipc::Channel;
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

/// Default VRAM-safe tile size for `realesrgan-ncnn-vulkan` (`-t 256`).
pub const DEFAULT_VRAM_SAFE_TILE_SIZE: u32 = 256;
pub const MIN_TILE_SIZE: u32 = 64;
pub const MAX_TILE_SIZE: u32 = 512;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum UpscaleFactor {
    #[serde(rename = "2")]
    X2 = 2,
    #[default]
    #[serde(rename = "4")]
    X4 = 4,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpscaleOptions {
    #[serde(default)]
    pub scale: UpscaleFactor,
    /// Model name supported by `realesrgan-ncnn-vulkan` (e.g. `realesrgan-x4plus`, `realesrgan-x4plus-anime`).
    #[serde(default = "default_upscaler_model")]
    pub model_name: String,
    /// Mandatory VRAM-safe tiling (`64..=512`, default `256`) to prevent GPU OOM crashes.
    #[serde(default = "default_tile_size")]
    pub tile_size: u32,
    /// Optional custom path to external `realesrgan-ncnn-vulkan` binary.
    #[serde(default)]
    pub custom_binary_path: Option<String>,
}

fn default_upscaler_model() -> String {
    "realesrgan-x4plus".to_string()
}

fn default_tile_size() -> u32 {
    DEFAULT_VRAM_SAFE_TILE_SIZE
}

impl Default for UpscaleOptions {
    fn default() -> Self {
        Self {
            scale: UpscaleFactor::X4,
            model_name: default_upscaler_model(),
            tile_size: DEFAULT_VRAM_SAFE_TILE_SIZE,
            custom_binary_path: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpscalerSidecarReport {
    pub available: bool,
    pub binary_path: Option<String>,
    pub default_tile_size: u32,
}

fn exe_suffix() -> &'static str {
    if cfg!(target_os = "windows") {
        ".exe"
    } else {
        ""
    }
}

/// Resolves the optional `realesrgan-ncnn-vulkan` sidecar or system binary.
pub fn resolve_upscaler_binary(custom_path: Option<&str>) -> Option<PathBuf> {
    if let Some(custom) = custom_path.map(str::trim).filter(|s| !s.is_empty()) {
        let candidate = PathBuf::from(custom);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    if let Ok(env_path) = std::env::var("LANCEA_REALESRGAN_PATH") {
        let trimmed = env_path.trim();
        if !trimmed.is_empty() {
            let candidate = PathBuf::from(trimmed);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    let triple = current_target_triple();
    let suffix = exe_suffix();
    let triple_name = format!("realesrgan-ncnn-vulkan-{triple}{suffix}");
    let plain_name = format!("realesrgan-ncnn-vulkan{suffix}");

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

pub fn probe_upscaler_sidecar(custom_path: Option<&str>) -> UpscalerSidecarReport {
    let found = resolve_upscaler_binary(custom_path);
    UpscalerSidecarReport {
        available: found.is_some(),
        binary_path: found.map(|p| p.to_string_lossy().into_owned()),
        default_tile_size: DEFAULT_VRAM_SAFE_TILE_SIZE,
    }
}

/// Clamps tile size to a strict VRAM-safe range (`64..=512`), never emitting untiled `-t 0`.
pub fn sanitize_vram_safe_tile_size(tile_size: u32) -> u32 {
    if tile_size == 0 {
        DEFAULT_VRAM_SAFE_TILE_SIZE
    } else {
        tile_size.clamp(MIN_TILE_SIZE, MAX_TILE_SIZE)
    }
}

/// Constructs CLI arguments for `realesrgan-ncnn-vulkan` with mandatory VRAM-safe tiling.
pub fn build_upscaler_args(
    input_path: &str,
    output_path: &str,
    target_format: &str,
    options: &UpscaleOptions,
) -> Vec<String> {
    let scale = match options.scale {
        UpscaleFactor::X2 => "2",
        UpscaleFactor::X4 => "4",
    };
    let safe_tile = sanitize_vram_safe_tile_size(options.tile_size);
    let fmt = match target_format
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase()
        .as_str()
    {
        "jpg" | "jpeg" => "jpg",
        "webp" => "webp",
        _ => "png",
    };
    let model = if options.model_name.trim().is_empty() {
        default_upscaler_model()
    } else {
        options.model_name.trim().to_string()
    };

    vec![
        "-i".into(),
        input_path.into(),
        "-o".into(),
        output_path.into(),
        "-s".into(),
        scale.into(),
        "-n".into(),
        model,
        "-t".into(),
        safe_tile.to_string(),
        "-f".into(),
        fmt.into(),
    ]
}

/// Parses `realesrgan-ncnn-vulkan` stderr percentage lines (e.g. `42.50%`).
pub fn parse_upscaler_progress_percent(line: &str) -> Option<f32> {
    let trimmed = line.trim();
    let pct_str = trimmed.strip_suffix('%')?;
    let val = pct_str.trim().parse::<f32>().ok()?;
    if val.is_finite() {
        Some(val.clamp(0.0, 99.9))
    } else {
        None
    }
}

/// Executes `realesrgan-ncnn-vulkan` with real-time progress streaming and zero-zombie cancellation.
pub async fn run_upscaler(
    job_id: &str,
    input_path: &str,
    output_path: &str,
    target_format: &str,
    options: &UpscaleOptions,
    on_progress: &Channel<JobProgressEvent>,
    cancel: CancellationToken,
) -> Result<u64, JobError> {
    let bin_path = resolve_upscaler_binary(options.custom_binary_path.as_deref()).ok_or_else(
        || JobError::EngineFailure {
            detail: "Sidecar opsional `realesrgan-ncnn-vulkan` tidak ditemukan. Tempatkan biner di src-tauri/binaries/ atau tentukan path eksternal di panel AI Studio.".into(),
        },
    )?;

    if let Some(parent) = Path::new(output_path).parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|err| JobError::from_io(err, parent.to_string_lossy()))?;
        }
    }

    let args = build_upscaler_args(input_path, output_path, target_format, options);
    let safe_tile = sanitize_vram_safe_tile_size(options.tile_size);
    let scale_num = match options.scale {
        UpscaleFactor::X2 => 2,
        UpscaleFactor::X4 => 4,
    };

    let mut cmd = Command::new(&bin_path);
    cmd.args(&args)
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = cmd.spawn().map_err(|err| JobError::EngineFailure {
        detail: format!("Gagal menjalankan realesrgan-ncnn-vulkan: {err}"),
    })?;

    let mut stderr = child.stderr.take().ok_or_else(|| JobError::EngineFailure {
        detail: "Gagal membuka pipe stderr realesrgan-ncnn-vulkan".into(),
    })?;

    let mut buf = [0u8; 1024];
    let mut pending = String::new();
    let mut last_lines: Vec<String> = Vec::new();

    loop {
        tokio::select! {
            biased;
            _ = cancel.cancelled() => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                let _ = tokio::fs::remove_file(output_path).await;
                return Err(JobError::Cancelled);
            }
            read_res = stderr.read(&mut buf) => {
                match read_res {
                    Ok(0) => break,
                    Ok(n) => {
                        pending.push_str(&String::from_utf8_lossy(&buf[..n]));
                        while let Some(pos) = pending.find(['\r', '\n']) {
                            let line = pending[..pos].trim().to_string();
                            pending.drain(..=pos);
                            if line.is_empty() {
                                continue;
                            }
                            if let Some(pct) = parse_upscaler_progress_percent(&line) {
                                let _ = on_progress.send(JobProgressEvent::Progress {
                                    job_id: job_id.to_string(),
                                    percent: pct,
                                    stage: format!(
                                        "Real-ESRGAN {scale_num}x (tile {safe_tile}px) · {pct:.0}%"
                                    ),
                                });
                            } else {
                                if last_lines.len() >= 6 {
                                    last_lines.remove(0);
                                }
                                last_lines.push(line);
                            }
                        }
                    }
                    Err(err) => {
                        let _ = child.kill().await;
                        let _ = child.wait().await;
                        let _ = tokio::fs::remove_file(output_path).await;
                        return Err(JobError::EngineFailure {
                            detail: format!("Gagal membaca stderr upscaler: {err}"),
                        });
                    }
                }
            }
        }
    }

    let status = tokio::select! {
        biased;
        _ = cancel.cancelled() => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            let _ = tokio::fs::remove_file(output_path).await;
            return Err(JobError::Cancelled);
        }
        res = child.wait() => res.map_err(|err| JobError::EngineFailure {
            detail: format!("Gagal menunggu proses upscaler: {err}"),
        })?
    };

    if !status.success() {
        let _ = tokio::fs::remove_file(output_path).await;
        let tail = last_lines.join(" | ");
        return Err(JobError::EngineFailure {
            detail: if tail.is_empty() {
                format!("realesrgan-ncnn-vulkan gagal ({status})")
            } else {
                format!("realesrgan-ncnn-vulkan gagal ({status}): {tail}")
            },
        });
    }

    let meta = tokio::fs::metadata(output_path)
        .await
        .map_err(|err| JobError::from_io(err, output_path))?;
    Ok(meta.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_vram_safe_tile_size_and_builds_args() {
        assert_eq!(sanitize_vram_safe_tile_size(0), DEFAULT_VRAM_SAFE_TILE_SIZE);
        assert_eq!(sanitize_vram_safe_tile_size(16), MIN_TILE_SIZE);
        assert_eq!(sanitize_vram_safe_tile_size(2048), MAX_TILE_SIZE);

        let opts = UpscaleOptions {
            scale: UpscaleFactor::X2,
            model_name: "realesrgan-x4plus".into(),
            tile_size: 0,
            custom_binary_path: None,
        };
        let args = build_upscaler_args("in.png", "out.webp", "webp", &opts);
        assert!(args.windows(2).any(|w| w == ["-s", "2"]));
        assert!(args.windows(2).any(|w| w == ["-t", "256"]));
        assert!(args.windows(2).any(|w| w == ["-f", "webp"]));
    }

    #[test]
    fn parses_realesrgan_progress_lines() {
        assert_eq!(parse_upscaler_progress_percent("42.50%"), Some(42.5));
        assert_eq!(parse_upscaler_progress_percent("100.00%"), Some(99.9));
        assert_eq!(parse_upscaler_progress_percent("loading model..."), None);
    }
}
