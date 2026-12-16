use crate::core::job::{
    ConverterEngine, JobError, JobProgressEvent, JobRequest, JobResult, WorkerPoolKind,
};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::OnceLock;
use std::time::Instant;
use tauri::ipc::Channel;
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;

/// Supported video container inputs (including ProRes in `.mov`).
pub const VIDEO_INPUT_EXTENSIONS: &[&str] =
    &["mp4", "mkv", "mov", "avi", "mts", "m2ts", "webm", "flv"];

/// Supported video & animation output formats.
pub const VIDEO_OUTPUT_FORMATS: &[&str] = &["mp4", "mkv", "mov", "webm", "gif", "webp"];

/// Supported audio extraction output formats.
pub const AUDIO_OUTPUT_FORMATS: &[&str] = &["mp3", "aac", "wav", "flac", "opus"];

/// Supported video frame/thumbnail extraction output formats.
pub const FRAME_OUTPUT_FORMATS: &[&str] = &["jpg", "jpeg", "webp"];

/// Strict hardware acceleration fallback priority chain:
/// NVENC -> QSV -> AMF -> VideoToolbox -> VAAPI -> CPU.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum HwAccelBackend {
    Nvenc,
    Qsv,
    Amf,
    VideoToolbox,
    Vaapi,
    Cpu,
}

impl HwAccelBackend {
    pub const FALLBACK_CHAIN: [HwAccelBackend; 6] = [
        HwAccelBackend::Nvenc,
        HwAccelBackend::Qsv,
        HwAccelBackend::Amf,
        HwAccelBackend::VideoToolbox,
        HwAccelBackend::Vaapi,
        HwAccelBackend::Cpu,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            HwAccelBackend::Nvenc => "NVIDIA NVENC",
            HwAccelBackend::Qsv => "Intel QSV",
            HwAccelBackend::Amf => "AMD AMF",
            HwAccelBackend::VideoToolbox => "Apple VideoToolbox",
            HwAccelBackend::Vaapi => "Linux VAAPI",
            HwAccelBackend::Cpu => "CPU Software",
        }
    }

    pub fn hwaccel_arg(self) -> Option<&'static str> {
        match self {
            HwAccelBackend::Nvenc => Some("cuda"),
            HwAccelBackend::Qsv => Some("qsv"),
            HwAccelBackend::Amf => Some("d3d11va"),
            HwAccelBackend::VideoToolbox => Some("videotoolbox"),
            HwAccelBackend::Vaapi => Some("vaapi"),
            HwAccelBackend::Cpu => None,
        }
    }

    /// Mandatory `-hwaccel_output_format` value required when GPU filters are active.
    pub fn hwaccel_output_format(self) -> Option<&'static str> {
        match self {
            HwAccelBackend::Nvenc => Some("cuda"),
            HwAccelBackend::Qsv => Some("qsv"),
            HwAccelBackend::Amf => Some("d3d11"),
            HwAccelBackend::VideoToolbox => Some("videotoolbox"),
            HwAccelBackend::Vaapi => Some("vaapi"),
            HwAccelBackend::Cpu => None,
        }
    }

    pub fn encoder_for_codec(self, codec: VideoCodec) -> Option<&'static str> {
        match (self, codec) {
            (HwAccelBackend::Nvenc, VideoCodec::H264) => Some("h264_nvenc"),
            (HwAccelBackend::Nvenc, VideoCodec::Hevc) => Some("hevc_nvenc"),
            (HwAccelBackend::Nvenc, VideoCodec::Av1) => Some("av1_nvenc"),

            (HwAccelBackend::Qsv, VideoCodec::H264) => Some("h264_qsv"),
            (HwAccelBackend::Qsv, VideoCodec::Hevc) => Some("hevc_qsv"),
            (HwAccelBackend::Qsv, VideoCodec::Av1) => Some("av1_qsv"),

            (HwAccelBackend::Amf, VideoCodec::H264) => Some("h264_amf"),
            (HwAccelBackend::Amf, VideoCodec::Hevc) => Some("hevc_amf"),
            (HwAccelBackend::Amf, VideoCodec::Av1) => Some("av1_amf"),

            (HwAccelBackend::VideoToolbox, VideoCodec::H264) => Some("h264_videotoolbox"),
            (HwAccelBackend::VideoToolbox, VideoCodec::Hevc) => Some("hevc_videotoolbox"),
            (HwAccelBackend::VideoToolbox, VideoCodec::Av1) => None,

            (HwAccelBackend::Vaapi, VideoCodec::H264) => Some("h264_vaapi"),
            (HwAccelBackend::Vaapi, VideoCodec::Hevc) => Some("hevc_vaapi"),
            (HwAccelBackend::Vaapi, VideoCodec::Av1) => Some("av1_vaapi"),

            (HwAccelBackend::Cpu, VideoCodec::H264) => Some("libx264"),
            (HwAccelBackend::Cpu, VideoCodec::Hevc) => Some("libx265"),
            (HwAccelBackend::Cpu, VideoCodec::Av1) => Some("libsvtav1"),
            (HwAccelBackend::Cpu, VideoCodec::Vp9) => Some("libvpx-vp9"),

            (_, VideoCodec::Vp9) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum VideoCodec {
    H264,
    Hevc,
    Av1,
    Vp9,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum FfmpegBinarySource {
    CustomPath,
    Sidecar,
    SystemPath,
    Missing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HwBackendStatus {
    pub backend: HwAccelBackend,
    pub label: String,
    pub available: bool,
    pub encoders: Vec<String>,
}

/// Startup & on-demand hardware acceleration probe report surfaced to the UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoHardwareReport {
    pub ffmpeg_found: bool,
    pub ffmpeg_path: Option<String>,
    pub binary_source: FfmpegBinarySource,
    pub version_line: Option<String>,
    pub lgpl_compliant: bool,
    pub active_backend: HwAccelBackend,
    pub fallback_chain: Vec<HwBackendStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoEngineOptions {
    #[serde(default)]
    pub codec: Option<VideoCodec>,
    /// 10-bit output toggle. H.264 10-bit is strictly forbidden and auto-routed to HEVC Main 10.
    #[serde(default)]
    pub bit_depth_10: bool,
    /// Optional explicit CRF override for Visually Lossless mode (CRF 0 is strictly forbidden).
    #[serde(default)]
    pub crf: Option<u8>,
    /// In Remux / Stream Copy mode (`-c:v copy`), optionally re-encode audio to AAC/Opus.
    #[serde(default)]
    pub compress_audio_on_remux: bool,
    /// Strip container metadata (`-map_metadata -1`). Defaults to true.
    #[serde(default = "default_true")]
    pub strip_metadata: bool,
    /// Optional GPU/video scale height (e.g., 1080, 720) — triggers mandatory `-hwaccel_output_format`.
    #[serde(default)]
    pub scale_height: Option<u32>,
    /// Enable GPU filter pipeline when hardware acceleration is active.
    #[serde(default)]
    pub use_gpu_filters: bool,
    /// Extract a single video frame/thumbnail instead of transcoding video.
    #[serde(default)]
    pub extract_frame: bool,
    /// Timestamp in seconds for single-frame / thumbnail extraction (default 1.0s).
    #[serde(default)]
    pub frame_timestamp_secs: Option<f64>,
    /// Optional user-provided external FFmpeg binary path.
    #[serde(default)]
    pub custom_ffmpeg_path: Option<String>,
    /// Force CPU software encoding even when a GPU backend is detected.
    #[serde(default)]
    pub force_cpu: bool,
}

fn default_true() -> bool {
    true
}

impl Default for VideoEngineOptions {
    fn default() -> Self {
        Self {
            codec: None,
            bit_depth_10: false,
            crf: None,
            compress_audio_on_remux: false,
            strip_metadata: true,
            scale_height: None,
            use_gpu_filters: false,
            extract_frame: false,
            frame_timestamp_secs: None,
            custom_ffmpeg_path: None,
            force_cpu: false,
        }
    }
}

/// Parsed real-time progress snapshot from a single FFmpeg stderr status line.
#[derive(Debug, Clone, PartialEq)]
pub struct FfmpegProgressSample {
    pub current_secs: f64,
    pub percent: f32,
    pub fps: Option<f32>,
    pub speed: Option<f32>,
    pub eta_secs: Option<u64>,
}

/// Computed bitrates for Target Web Size two-pass encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TwoPassBitratePlan {
    pub video_kbps: u32,
    pub audio_kbps: u32,
}

/// Cached startup hardware probe state (re-probable when custom FFmpeg path changes).
static HW_PROBE_CACHE: OnceLock<RwLock<Option<VideoHardwareReport>>> = OnceLock::new();

fn hw_cache() -> &'static RwLock<Option<VideoHardwareReport>> {
    HW_PROBE_CACHE.get_or_init(|| RwLock::new(None))
}

/// Returns the Tauri sidecar target triple for the compiled platform.
pub fn current_target_triple() -> &'static str {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        "x86_64-pc-windows-msvc"
    }
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    {
        "aarch64-pc-windows-msvc"
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        "aarch64-apple-darwin"
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        "x86_64-apple-darwin"
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        "x86_64-unknown-linux-gnu"
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        "aarch64-unknown-linux-gnu"
    }
    #[cfg(not(any(
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
    )))]
    {
        "unknown"
    }
}

fn exe_suffix() -> &'static str {
    if cfg!(target_os = "windows") {
        ".exe"
    } else {
        ""
    }
}

/// Resolves the FFmpeg binary path in priority order:
/// 1. User-provided `custom_path` or `LANCEA_FFMPEG_PATH` env var
/// 2. Tauri sidecar (`externalBin` with target triple suffix or bundled adjacent `ffmpeg`)
/// 3. External FFmpeg detected in system `PATH`
pub fn resolve_ffmpeg_binary(custom_path: Option<&str>) -> (Option<PathBuf>, FfmpegBinarySource) {
    if let Some(custom) = custom_path.map(str::trim).filter(|s| !s.is_empty()) {
        let candidate = PathBuf::from(custom);
        if candidate.is_file() {
            return (Some(candidate), FfmpegBinarySource::CustomPath);
        }
    }

    if let Ok(env_path) = std::env::var("LANCEA_FFMPEG_PATH") {
        let trimmed = env_path.trim();
        if !trimmed.is_empty() {
            let candidate = PathBuf::from(trimmed);
            if candidate.is_file() {
                return (Some(candidate), FfmpegBinarySource::CustomPath);
            }
        }
    }

    let triple = current_target_triple();
    let suffix = exe_suffix();
    let sidecar_triple_name = format!("ffmpeg-{triple}{suffix}");
    let sidecar_plain_name = format!("ffmpeg{suffix}");

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            let candidates = [
                exe_dir.join(&sidecar_triple_name),
                exe_dir.join(&sidecar_plain_name),
                exe_dir.join("binaries").join(&sidecar_triple_name),
                exe_dir
                    .parent()
                    .map(|p| p.join("binaries").join(&sidecar_triple_name))
                    .unwrap_or_default(),
            ];
            for candidate in candidates {
                if !candidate.as_os_str().is_empty() && candidate.is_file() {
                    return (Some(candidate), FfmpegBinarySource::Sidecar);
                }
            }
        }
    }

    if let Some(system_bin) = find_in_path(&sidecar_plain_name) {
        return (Some(system_bin), FfmpegBinarySource::SystemPath);
    }

    (None, FfmpegBinarySource::Missing)
}

fn find_in_path(binary_name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(binary_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn new_hidden_command(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    cmd.kill_on_drop(true);
    #[cfg(target_os = "windows")]
    {
        // CREATE_NO_WINDOW prevents flashing console windows on Windows desktop builds.
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

/// Runs startup hardware acceleration probing (`NVENC -> QSV -> AMF -> VideoToolbox -> VAAPI -> CPU`)
/// and caches the result for fast reuse across jobs.
pub async fn probe_hardware_acceleration(
    custom_ffmpeg_path: Option<String>,
    force_refresh: bool,
) -> VideoHardwareReport {
    if !force_refresh && custom_ffmpeg_path.is_none() {
        if let Some(cached) = hw_cache().read().await.clone() {
            return cached;
        }
    }

    let report = run_hardware_probe(custom_ffmpeg_path.as_deref()).await;

    if custom_ffmpeg_path.is_none() {
        let mut guard = hw_cache().write().await;
        *guard = Some(report.clone());
    }

    report
}

async fn run_hardware_probe(custom_ffmpeg_path: Option<&str>) -> VideoHardwareReport {
    let (bin_opt, source) = resolve_ffmpeg_binary(custom_ffmpeg_path);
    let Some(ffmpeg_bin) = bin_opt else {
        return VideoHardwareReport {
            ffmpeg_found: false,
            ffmpeg_path: None,
            binary_source: FfmpegBinarySource::Missing,
            version_line: None,
            lgpl_compliant: true,
            active_backend: HwAccelBackend::Cpu,
            fallback_chain: HwAccelBackend::FALLBACK_CHAIN
                .iter()
                .map(|b| HwBackendStatus {
                    backend: *b,
                    label: b.display_name().to_string(),
                    available: false,
                    encoders: Vec::new(),
                })
                .collect(),
        };
    };

    let version_out = new_hidden_command(&ffmpeg_bin)
        .args(["-hide_banner", "-version"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .ok();

    let (version_line, lgpl_compliant) = match version_out {
        Some(out) => {
            let text = String::from_utf8_lossy(&out.stdout);
            let first = text.lines().next().map(str::trim).map(String::from);
            // User-provided external binaries are always permitted; sidecar builds must be LGPL (no --enable-gpl).
            let has_gpl_flag = text.contains("--enable-gpl");
            let compliant = source != FfmpegBinarySource::Sidecar || !has_gpl_flag;
            (first, compliant)
        }
        None => (None, true),
    };

    let encoders_text = new_hidden_command(&ffmpeg_bin)
        .args(["-hide_banner", "-encoders"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();

    let hwaccels_text = new_hidden_command(&ffmpeg_bin)
        .args(["-hide_banner", "-hwaccels"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();

    let mut statuses = Vec::with_capacity(HwAccelBackend::FALLBACK_CHAIN.len());
    let mut active_backend = HwAccelBackend::Cpu;
    let mut found_gpu = false;

    for backend in HwAccelBackend::FALLBACK_CHAIN {
        let candidate_encoders: Vec<String> = [
            VideoCodec::H264,
            VideoCodec::Hevc,
            VideoCodec::Av1,
            VideoCodec::Vp9,
        ]
        .iter()
        .filter_map(|c| backend.encoder_for_codec(*c))
        .filter(|enc| encoder_listed(&encoders_text, enc))
        .map(String::from)
        .collect();

        let available = if backend == HwAccelBackend::Cpu {
            !candidate_encoders.is_empty()
                || encoder_listed(&encoders_text, "libopenh264")
                || encoder_listed(&encoders_text, "libaom-av1")
        } else {
            let hw_listed = backend
                .hwaccel_arg()
                .map(|arg| hwaccel_listed(&hwaccels_text, arg))
                .unwrap_or(false);

            if !candidate_encoders.is_empty() && (hw_listed || backend == HwAccelBackend::Amf) {
                // Run a lightweight 1-frame hardware encoder probe so missing GPU drivers fall back cleanly.
                probe_encoder_smoke_test(&ffmpeg_bin, &candidate_encoders[0]).await
            } else {
                false
            }
        };

        if available && !found_gpu && backend != HwAccelBackend::Cpu {
            active_backend = backend;
            found_gpu = true;
        }

        statuses.push(HwBackendStatus {
            backend,
            label: backend.display_name().to_string(),
            available,
            encoders: candidate_encoders,
        });
    }

    VideoHardwareReport {
        ffmpeg_found: true,
        ffmpeg_path: Some(ffmpeg_bin.to_string_lossy().into_owned()),
        binary_source: source,
        version_line,
        lgpl_compliant,
        active_backend,
        fallback_chain: statuses,
    }
}

fn encoder_listed(encoders_output: &str, encoder_name: &str) -> bool {
    encoders_output
        .lines()
        .any(|line| line.split_whitespace().nth(1) == Some(encoder_name))
}

fn hwaccel_listed(hwaccels_output: &str, hwaccel_name: &str) -> bool {
    hwaccels_output
        .lines()
        .any(|line| line.trim() == hwaccel_name)
}

async fn probe_encoder_smoke_test(ffmpeg_bin: &Path, encoder_name: &str) -> bool {
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(4),
        new_hidden_command(ffmpeg_bin)
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=c=black:s=128x128:d=0.04",
                "-frames:v",
                "1",
                "-c:v",
                encoder_name,
                "-f",
                "null",
                null_device(),
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status(),
    )
    .await;

    matches!(result, Ok(Ok(status)) if status.success())
}

fn null_device() -> &'static str {
    if cfg!(target_os = "windows") {
        "NUL"
    } else {
        "/dev/null"
    }
}

/// Selects the highest-priority backend & encoder from the fallback chain for the requested codec.
pub fn select_backend_and_encoder(
    report: &VideoHardwareReport,
    codec: VideoCodec,
    force_cpu: bool,
) -> (HwAccelBackend, String) {
    if !force_cpu {
        for status in &report.fallback_chain {
            if !status.available || status.backend == HwAccelBackend::Cpu {
                continue;
            }
            if let Some(enc) = status.backend.encoder_for_codec(codec) {
                if status.encoders.iter().any(|e| e == enc) {
                    return (status.backend, enc.to_string());
                }
            }
        }
    }

    // CPU fallback (prefer LGPL-safe encoder if GPL encoder is not present in binary).
    let cpu_status = report
        .fallback_chain
        .iter()
        .find(|s| s.backend == HwAccelBackend::Cpu);

    let preferred = match codec {
        VideoCodec::H264 => {
            if cpu_status.is_some_and(|s| s.encoders.iter().any(|e| e == "libx264")) {
                "libx264"
            } else {
                "libopenh264"
            }
        }
        VideoCodec::Hevc => "libx265",
        VideoCodec::Av1 => {
            if cpu_status.is_some_and(|s| s.encoders.iter().any(|e| e == "libsvtav1")) {
                "libsvtav1"
            } else {
                "libaom-av1"
            }
        }
        VideoCodec::Vp9 => "libvpx-vp9",
    };

    (HwAccelBackend::Cpu, preferred.to_string())
}

/// Resolves the effective codec while enforcing the strict rule:
/// **H.264 10-bit is forbidden — automatically route 10-bit requests to HEVC Main 10.**
pub fn resolve_effective_codec(
    target_format: &str,
    requested: Option<VideoCodec>,
    bit_depth_10: bool,
) -> VideoCodec {
    let base = match target_format {
        "webm" => match requested {
            Some(VideoCodec::Av1) => VideoCodec::Av1,
            _ => VideoCodec::Vp9,
        },
        _ => requested.unwrap_or(VideoCodec::H264),
    };

    if bit_depth_10 && base == VideoCodec::H264 {
        VideoCodec::Hevc
    } else {
        base
    }
}

/// Maps UI quality (1..=100) and optional explicit CRF override into a safe CRF value.
/// Strictly forbids CRF 0 (returns `InvalidConfiguration` if `explicit_crf == Some(0)`).
pub fn resolve_visually_lossless_crf(
    codec: VideoCodec,
    ui_quality: u8,
    explicit_crf: Option<u8>,
) -> Result<u8, JobError> {
    if let Some(crf) = explicit_crf {
        if crf == 0 {
            return Err(JobError::InvalidConfiguration {
                detail: "CRF 0 dilarang karena menghasilkan bitstream lossless masif dan tidak kompatibel web/hardware. Gunakan CRF 17-18 (H.264) atau ekuivalen HEVC.".into(),
            });
        }
        return Ok(crf.clamp(14, 35));
    }

    // Default UI quality 84 -> H.264 CRF 18, HEVC CRF 20, AV1 CRF 26, VP9 CRF 24.
    let q = ui_quality.clamp(50, 100);
    let offset = ((100u16.saturating_sub(q as u16)) / 8) as u8; // 0..=6
    let crf = match codec {
        VideoCodec::H264 => (16 + offset).clamp(17, 24),
        VideoCodec::Hevc => (18 + offset).clamp(19, 26),
        VideoCodec::Av1 => (24 + offset).clamp(24, 32),
        VideoCodec::Vp9 => (22 + offset).clamp(22, 30),
    };
    Ok(crf)
}

/// Computes video & audio bitrates (kbps) for automated two-pass Target Web Size encoding.
pub fn compute_two_pass_bitrates(
    target_bytes: u64,
    duration_secs: f64,
) -> Result<TwoPassBitratePlan, JobError> {
    if target_bytes < 50_000 {
        return Err(JobError::InvalidConfiguration {
            detail: "Target ukuran video terlalu kecil (minimal 50 KB).".into(),
        });
    }
    if !duration_secs.is_finite() || duration_secs <= 0.1 {
        return Err(JobError::CorruptOrUnreadable {
            path: "input".into(),
            detail: "Durasi video tidak valid untuk perhitungan two-pass bitrate.".into(),
        });
    }

    // Reserve 4% for container muxing overhead.
    let total_kbps = ((target_bytes as f64 * 8.0) / duration_secs / 1000.0) * 0.96;
    let audio_kbps: u32 = if total_kbps < 400.0 {
        64
    } else if total_kbps < 1200.0 {
        96
    } else {
        128
    };
    let video_kbps = (total_kbps - audio_kbps as f64).floor().max(100.0) as u32;

    Ok(TwoPassBitratePlan {
        video_kbps,
        audio_kbps,
    })
}

/// Builds the complete FFmpeg CLI argument vector for a single pass or direct conversion.
/// Enforces:
/// - Mandatory `-hwaccel_output_format` whenever GPU filters are active
/// - Prohibition of CRF 0
/// - Prohibition of H.264 10-bit (routed to HEVC Main 10)
#[allow(clippy::too_many_arguments)]
pub fn build_ffmpeg_args(
    input_path: &str,
    output_path: &str,
    target_format: &str,
    mode: &crate::core::job::CompressionMode,
    options: &VideoEngineOptions,
    backend: HwAccelBackend,
    encoder: &str,
    two_pass: Option<(u8, &str, TwoPassBitratePlan)>,
) -> Result<Vec<String>, JobError> {
    let fmt = target_format.trim().trim_start_matches('.').to_ascii_lowercase();
    let mut args: Vec<String> = vec![
        "-hide_banner".into(),
        "-y".into(),
        "-stats".into(),
        "-loglevel".into(),
        "info".into(),
    ];

    // 1. Frame / Thumbnail extraction (.jpg or .webp with extract_frame)
    if fmt == "jpg" || fmt == "jpeg" || (fmt == "webp" && options.extract_frame) {
        let ts = options.frame_timestamp_secs.unwrap_or(1.0).max(0.0);
        args.extend([
            "-ss".into(),
            format!("{ts:.3}"),
            "-i".into(),
            input_path.into(),
            "-frames:v".into(),
            "1".into(),
        ]);
        if fmt == "webp" {
            args.extend(["-c:v".into(), "libwebp".into(), "-quality".into(), "88".into()]);
        } else {
            args.extend(["-q:v".into(), "2".into()]);
        }
        args.push(output_path.into());
        return Ok(args);
    }

    // 2. Audio extraction (.mp3, .aac, .wav, .flac, .opus)
    if AUDIO_OUTPUT_FORMATS.contains(&fmt.as_str()) {
        args.extend(["-i".into(), input_path.into(), "-vn".into()]);
        if options.strip_metadata {
            args.extend(["-map_metadata".into(), "-1".into()]);
        }
        match fmt.as_str() {
            "mp3" => args.extend(["-c:a".into(), "libmp3lame".into(), "-q:a".into(), "2".into()]),
            "aac" => args.extend(["-c:a".into(), "aac".into(), "-b:a".into(), "192k".into()]),
            "wav" => args.extend(["-c:a".into(), "pcm_s16le".into()]),
            "flac" => args.extend(["-c:a".into(), "flac".into(), "-compression_level".into(), "6".into()]),
            "opus" => args.extend(["-c:a".into(), "libopus".into(), "-b:a".into(), "128k".into()]),
            _ => {}
        }
        args.push(output_path.into());
        return Ok(args);
    }

    // 3. Animation outputs (.gif, animated .webp)
    if fmt == "gif" {
        let scale_h = options.scale_height.unwrap_or(480).clamp(120, 1080);
        args.extend([
            "-i".into(),
            input_path.into(),
            "-vf".into(),
            format!(
                "fps=15,scale=-1:{scale_h}:flags=lanczos,split[s0][s1];[s0]palettegen=stats_mode=diff[p];[s1][p]paletteuse=dither=bayer:bayer_scale=3"
            ),
            "-loop".into(),
            "0".into(),
            output_path.into(),
        ]);
        return Ok(args);
    }

    if fmt == "webp" {
        let scale_h = options.scale_height.unwrap_or(720).clamp(120, 1080);
        args.extend([
            "-i".into(),
            input_path.into(),
            "-vf".into(),
            format!("fps=15,scale=-1:{scale_h}:flags=lanczos"),
            "-c:v".into(),
            "libwebp".into(),
            "-lossless".into(),
            "0".into(),
            "-compression_level".into(),
            "4".into(),
            "-q:v".into(),
            "78".into(),
            "-loop".into(),
            "0".into(),
            "-an".into(),
            output_path.into(),
        ]);
        return Ok(args);
    }

    // 4. Mode 1: Remux / Stream Copy (`-c:v copy`) — zero video re-encoding.
    if matches!(mode, crate::core::job::CompressionMode::Lossless) {
        args.extend(["-i".into(), input_path.into(), "-c:v".into(), "copy".into()]);
        if options.strip_metadata {
            args.extend(["-map_metadata".into(), "-1".into()]);
        }
        if options.compress_audio_on_remux {
            if fmt == "webm" {
                args.extend(["-c:a".into(), "libopus".into(), "-b:a".into(), "128k".into()]);
            } else {
                args.extend(["-c:a".into(), "aac".into(), "-b:a".into(), "192k".into()]);
            }
        } else {
            args.extend(["-c:a".into(), "copy".into()]);
        }
        if fmt == "mp4" || fmt == "mov" {
            args.extend(["-movflags".into(), "+faststart".into()]);
        }
        args.push(output_path.into());
        return Ok(args);
    }

    // 5. Video Re-Encode (Visually Lossless or Target Web Size Two-Pass)
    let codec = resolve_effective_codec(&fmt, options.codec, options.bit_depth_10);
    let gpu_filter_active =
        backend != HwAccelBackend::Cpu && (options.use_gpu_filters || options.scale_height.is_some());

    // Emit HWAccel decode flags BEFORE `-i`.
    if let Some(hw_arg) = backend.hwaccel_arg() {
        args.extend(["-hwaccel".into(), hw_arg.into()]);
        // MANDATORY rule: emit `-hwaccel_output_format` whenever GPU filters are active.
        if gpu_filter_active {
            if let Some(out_fmt) = backend.hwaccel_output_format() {
                args.extend(["-hwaccel_output_format".into(), out_fmt.into()]);
            }
        }
    }

    args.extend(["-i".into(), input_path.into()]);

    if options.strip_metadata {
        args.extend(["-map_metadata".into(), "-1".into()]);
    }

    // Optional GPU/CPU scaling filtergraph
    if let Some(height) = options.scale_height {
        let clamped_h = height.clamp(144, 4320);
        let filter = if gpu_filter_active {
            match backend {
                HwAccelBackend::Nvenc => format!("scale_cuda=-2:{clamped_h}"),
                HwAccelBackend::Qsv => format!("scale_qsv=w=-2:h={clamped_h}"),
                HwAccelBackend::Vaapi => format!("scale_vaapi=w=-2:h={clamped_h}"),
                _ => format!("scale=-2:{clamped_h}"),
            }
        } else {
            format!("scale=-2:{clamped_h}")
        };
        args.extend(["-vf".into(), filter]);
    }

    args.extend(["-c:v".into(), encoder.into()]);

    // 10-bit pixel format & profile (NEVER H.264 10-bit; always HEVC Main 10 or AV1 10-bit)
    if options.bit_depth_10 && codec == VideoCodec::Hevc {
        args.extend(["-profile:v".into(), "main10".into()]);
        if !gpu_filter_active {
            let pix_fmt = if backend == HwAccelBackend::Cpu {
                "yuv420p10le"
            } else {
                "p010le"
            };
            args.extend(["-pix_fmt".into(), pix_fmt.into()]);
        }
    } else if !gpu_filter_active && backend == HwAccelBackend::Cpu {
        args.extend(["-pix_fmt".into(), "yuv420p".into()]);
    }

    match (mode, two_pass) {
        (crate::core::job::CompressionMode::VisuallyLossless { quality }, _) => {
            let crf = resolve_visually_lossless_crf(codec, *quality, options.crf)?;
            match backend {
                HwAccelBackend::Nvenc => {
                    args.extend([
                        "-preset".into(),
                        "p5".into(),
                        "-rc".into(),
                        "vbr".into(),
                        "-cq".into(),
                        crf.to_string(),
                        "-b:v".into(),
                        "0".into(),
                    ]);
                }
                HwAccelBackend::Qsv => {
                    args.extend([
                        "-global_quality".into(),
                        crf.to_string(),
                        "-preset".into(),
                        "medium".into(),
                    ]);
                }
                HwAccelBackend::Amf => {
                    args.extend([
                        "-rc".into(),
                        "cqp".into(),
                        "-qp_i".into(),
                        crf.to_string(),
                        "-qp_p".into(),
                        crf.to_string(),
                    ]);
                }
                HwAccelBackend::VideoToolbox => {
                    let vt_q = (100u8.saturating_sub(crf.saturating_mul(2))).clamp(45, 85);
                    args.extend(["-q:v".into(), vt_q.to_string()]);
                }
                HwAccelBackend::Vaapi => {
                    args.extend(["-rc_mode".into(), "CQP".into(), "-qp".into(), crf.to_string()]);
                }
                HwAccelBackend::Cpu => {
                    args.extend(["-crf".into(), crf.to_string()]);
                    if codec == VideoCodec::Vp9 {
                        args.extend(["-b:v".into(), "0".into()]);
                    } else if codec == VideoCodec::Av1 {
                        args.extend(["-preset".into(), "6".into()]);
                    } else {
                        args.extend(["-preset".into(), "medium".into()]);
                    }
                }
            }
        }
        (crate::core::job::CompressionMode::TargetSize { .. }, Some((pass_num, log_prefix, plan))) => {
            args.extend([
                "-b:v".into(),
                format!("{}k", plan.video_kbps),
                "-pass".into(),
                pass_num.to_string(),
                "-passlogfile".into(),
                log_prefix.into(),
            ]);
            if pass_num == 1 {
                args.extend(["-an".into(), "-f".into(), "null".into(), null_device().into()]);
                return Ok(args);
            }
        }
        _ => {}
    }

    // Audio encoding for final output pass
    let audio_kbps = two_pass.map(|(_, _, p)| p.audio_kbps).unwrap_or(192);
    if fmt == "webm" {
        args.extend([
            "-c:a".into(),
            "libopus".into(),
            "-b:a".into(),
            format!("{audio_kbps}k"),
        ]);
    } else {
        args.extend([
            "-c:a".into(),
            "aac".into(),
            "-b:a".into(),
            format!("{audio_kbps}k"),
        ]);
    }

    if fmt == "mp4" || fmt == "mov" {
        args.extend(["-movflags".into(), "+faststart".into()]);
    }

    args.push(output_path.into());
    Ok(args)
}

/// Parses `Duration: HH:MM:SS.xx` from FFmpeg stderr header output.
pub fn parse_ffmpeg_duration(stderr_text: &str) -> Option<f64> {
    let idx = stderr_text.find("Duration:")?;
    let rest = stderr_text[idx + "Duration:".len()..].trim_start();
    let token = rest.split(',').next()?.trim();
    parse_hms_timestamp(token)
}

/// Parses an `HH:MM:SS.xx` timestamp into total seconds.
pub fn parse_hms_timestamp(ts: &str) -> Option<f64> {
    let trimmed = ts.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("N/A") {
        return None;
    }
    let mut parts = trimmed.split(':');
    let hours: f64 = parts.next()?.parse().ok()?;
    let mins: f64 = parts.next()?.parse().ok()?;
    let secs: f64 = parts.next()?.parse().ok()?;
    if hours < 0.0 || mins < 0.0 || secs < 0.0 {
        return None;
    }
    Some(hours * 3600.0 + mins * 60.0 + secs)
}

/// Parses a real-time FFmpeg stderr progress chunk into percent, fps, speed, and ETA.
pub fn parse_ffmpeg_stderr_line(
    line: &str,
    total_duration_secs: Option<f64>,
    elapsed_secs: Option<f64>,
) -> Option<FfmpegProgressSample> {
    let time_str = extract_kv_token(line, "time=")?;
    let current_secs = parse_hms_timestamp(time_str)?;

    let fps = extract_kv_token(line, "fps=")
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v > 0.0);

    let speed = extract_kv_token(line, "speed=")
        .map(|v| v.trim_end_matches('x'))
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v > 0.0);

    let (percent, eta_secs) = match total_duration_secs {
        Some(total) if total > 0.0 => {
            let pct = ((current_secs / total) * 100.0).clamp(0.0, 99.9) as f32;
            let remaining = (total - current_secs).max(0.0);
            let eta = if let Some(spd) = speed {
                Some((remaining / spd as f64).ceil() as u64)
            } else if let Some(elapsed) = elapsed_secs {
                if current_secs > 0.25 && elapsed > 0.25 {
                    let eff_speed = current_secs / elapsed;
                    Some((remaining / eff_speed).ceil() as u64)
                } else {
                    None
                }
            } else {
                None
            };
            (pct, eta)
        }
        _ => (0.0, None),
    };

    Some(FfmpegProgressSample {
        current_secs,
        percent,
        fps,
        speed,
        eta_secs,
    })
}

fn extract_kv_token<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let start = line.find(key)? + key.len();
    let rest = line[start..].trim_start();
    let token = rest.split_whitespace().next()?;
    if token.eq_ignore_ascii_case("N/A") {
        None
    } else {
        Some(token)
    }
}

pub fn format_eta(eta_secs: u64) -> String {
    let hrs = eta_secs / 3600;
    let mins = (eta_secs % 3600) / 60;
    let secs = eta_secs % 60;
    if hrs > 0 {
        format!("{hrs:02}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

async fn probe_input_duration(ffmpeg_bin: &Path, input_path: &str) -> Option<f64> {
    let out = new_hidden_command(ffmpeg_bin)
        .args(["-hide_banner", "-i", input_path])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .await
        .ok()?;
    let stderr_text = String::from_utf8_lossy(&out.stderr);
    parse_ffmpeg_duration(&stderr_text)
}

/// Spawns FFmpeg, streams stderr progress to `tauri::ipc::Channel`, and guarantees
/// immediate `kill()` + `wait()` reaping on cancellation so zero zombie processes remain.
#[allow(clippy::too_many_arguments)]
async fn run_ffmpeg_with_progress(
    ffmpeg_bin: &Path,
    args: &[String],
    job_id: &str,
    stage_prefix: &str,
    total_duration_secs: Option<f64>,
    progress_offset: f32,
    progress_scale: f32,
    on_progress: &Channel<JobProgressEvent>,
    cancel: CancellationToken,
) -> Result<(), JobError> {
    let mut child = new_hidden_command(ffmpeg_bin)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| JobError::EngineFailure {
            detail: format!("Gagal menjalankan FFmpeg: {err}"),
        })?;

    let mut stderr = child.stderr.take().ok_or_else(|| JobError::EngineFailure {
        detail: "Gagal membuka pipe stderr FFmpeg".into(),
    })?;

    let started = Instant::now();
    let mut detected_duration = total_duration_secs;
    let mut buf = [0u8; 2048];
    let mut pending = String::new();
    let mut last_error_lines: Vec<String> = Vec::new();

    loop {
        tokio::select! {
            biased;
            _ = cancel.cancelled() => {
                // Immediately terminate and reap child process to prevent any zombie process.
                let _ = child.kill().await;
                let _ = child.wait().await;
                return Err(JobError::Cancelled);
            }
            read_res = stderr.read(&mut buf) => {
                match read_res {
                    Ok(0) => break,
                    Ok(n) => {
                        let chunk = String::from_utf8_lossy(&buf[..n]);
                        pending.push_str(&chunk);

                        while let Some(pos) = pending.find(['\r', '\n']) {
                            let line = pending[..pos].trim().to_string();
                            pending.drain(..=pos);
                            if line.is_empty() {
                                continue;
                            }

                            if detected_duration.is_none() {
                                if let Some(dur) = parse_ffmpeg_duration(&line) {
                                    detected_duration = Some(dur);
                                }
                            }

                            if let Some(sample) = parse_ffmpeg_stderr_line(
                                &line,
                                detected_duration,
                                Some(started.elapsed().as_secs_f64()),
                            ) {
                                let scaled_pct = (progress_offset + sample.percent * progress_scale)
                                    .clamp(0.0, 99.9);
                                let mut telemetry_parts = vec![stage_prefix.to_string()];
                                if let Some(fps) = sample.fps {
                                    telemetry_parts.push(format!("{fps:.1} fps"));
                                }
                                if let Some(eta) = sample.eta_secs {
                                    telemetry_parts.push(format!("ETA {}", format_eta(eta)));
                                }
                                let _ = on_progress.send(JobProgressEvent::VideoProgress {
                                    job_id: job_id.to_string(),
                                    percent: scaled_pct,
                                    stage: telemetry_parts.join(" · "),
                                    fps: sample.fps,
                                    eta_secs: sample.eta_secs,
                                });
                            } else {
                                if last_error_lines.len() >= 8 {
                                    last_error_lines.remove(0);
                                }
                                last_error_lines.push(line);
                            }
                        }
                    }
                    Err(err) => {
                        let _ = child.kill().await;
                        let _ = child.wait().await;
                        return Err(JobError::EngineFailure {
                            detail: format!("Gagal membaca stderr FFmpeg: {err}"),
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
            return Err(JobError::Cancelled);
        }
        wait_res = child.wait() => {
            wait_res.map_err(|err| JobError::EngineFailure {
                detail: format!("Gagal menunggu proses FFmpeg: {err}"),
            })?
        }
    };

    if !status.success() {
        let tail = last_error_lines.join(" | ");
        return Err(JobError::EngineFailure {
            detail: if tail.is_empty() {
                format!("FFmpeg keluar dengan kode status {status}")
            } else {
                format!("FFmpeg gagal ({status}): {tail}")
            },
        });
    }

    Ok(())
}

async fn cleanup_two_pass_logs(prefix: &Path) {
    let base = prefix.to_string_lossy();
    let candidates = [
        format!("{base}-0.log"),
        format!("{base}-0.log.mbtree"),
        format!("{base}-0.log.temp"),
    ];
    for path in candidates {
        let _ = tokio::fs::remove_file(path).await;
    }
}

/// FFmpeg Video & Audio Conversion Engine with GPU HWAccel Auto-Fallback.
pub struct VideoAudioEngine;

#[async_trait]
impl ConverterEngine for VideoAudioEngine {
    fn name(&self) -> &'static str {
        "VideoAudioEngine(FFmpeg-HWAccel)"
    }

    fn supports(&self, category: &str, target_format: &str) -> bool {
        let fmt = target_format.trim().trim_start_matches('.').to_ascii_lowercase();
        category == "video"
            && (VIDEO_OUTPUT_FORMATS.contains(&fmt.as_str())
                || AUDIO_OUTPUT_FORMATS.contains(&fmt.as_str())
                || FRAME_OUTPUT_FORMATS.contains(&fmt.as_str()))
    }

    fn supports_request(&self, request: &JobRequest) -> bool {
        if self.supports(&request.category, &request.target_format) {
            return true;
        }
        // Also intercept video files dropped while on the Web tab.
        let ext = Path::new(&request.input_path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let fmt = request
            .target_format
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase();
        VIDEO_INPUT_EXTENSIONS.contains(&ext.as_str())
            && (VIDEO_OUTPUT_FORMATS.contains(&fmt.as_str())
                || AUDIO_OUTPUT_FORMATS.contains(&fmt.as_str())
                || FRAME_OUTPUT_FORMATS.contains(&fmt.as_str()))
    }

    fn preferred_pool(&self) -> WorkerPoolKind {
        WorkerPoolKind::GpuAi
    }

    async fn convert(
        &self,
        request: &JobRequest,
        on_progress: &Channel<JobProgressEvent>,
        cancel: CancellationToken,
    ) -> Result<JobResult, JobError> {
        let started = Instant::now();
        let options: VideoEngineOptions = request
            .options
            .as_ref()
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();

        let input_meta = tokio::fs::metadata(&request.input_path)
            .await
            .map_err(|err| JobError::from_io(err, &request.input_path))?;
        let input_bytes = input_meta.len();

        let report = probe_hardware_acceleration(options.custom_ffmpeg_path.clone(), false).await;
        let ffmpeg_bin = report
            .ffmpeg_path
            .as_deref()
            .map(PathBuf::from)
            .ok_or_else(|| JobError::EngineFailure {
                detail: "Biner FFmpeg sidecar atau sistem tidak ditemukan. Tempatkan sidecar LGPL di src-tauri/binaries/ atau tentukan path FFmpeg eksternal.".into(),
            })?;

        if let Some(parent) = Path::new(&request.output_path).parent() {
            if !parent.as_os_str().is_empty() {
                tokio::fs::create_dir_all(parent)
                    .await
                    .map_err(|err| JobError::from_io(err, parent.to_string_lossy()))?;
            }
        }

        let target_fmt = request
            .target_format
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase();
        let effective_codec =
            resolve_effective_codec(&target_fmt, options.codec, options.bit_depth_10);
        let (backend, encoder) =
            select_backend_and_encoder(&report, effective_codec, options.force_cpu);

        let duration_secs = probe_input_duration(&ffmpeg_bin, &request.input_path).await;

        let is_two_pass_video = matches!(
            request.compression_mode,
            crate::core::job::CompressionMode::TargetSize { .. }
        ) && !AUDIO_OUTPUT_FORMATS.contains(&target_fmt.as_str())
            && !matches!(target_fmt.as_str(), "gif" | "jpg" | "jpeg")
            && !(target_fmt == "webp");

        let run_result = if is_two_pass_video {
            let target_bytes = match request.compression_mode {
                crate::core::job::CompressionMode::TargetSize { target_bytes } => target_bytes,
                _ => 0,
            };
            let dur = duration_secs.ok_or_else(|| JobError::CorruptOrUnreadable {
                path: request.input_path.clone(),
                detail: "Tidak dapat membaca durasi video untuk mode Target Ukuran Web (two-pass)."
                    .into(),
            })?;
            let plan = compute_two_pass_bitrates(target_bytes, dur)?;
            let log_prefix = std::env::temp_dir()
                .join(format!("lancea_2pass_{}", uuid::Uuid::new_v4()));
            let log_prefix_str = log_prefix.to_string_lossy().into_owned();

            // Two-pass rate control requires CPU encoders (e.g. libx264/libx265/libvpx-vp9/libsvtav1)
            // for deterministic two-pass log analysis.
            let (tp_backend, tp_encoder) =
                select_backend_and_encoder(&report, effective_codec, true);

            let pass1_args = build_ffmpeg_args(
                &request.input_path,
                &request.output_path,
                &target_fmt,
                &request.compression_mode,
                &options,
                tp_backend,
                &tp_encoder,
                Some((1, &log_prefix_str, plan)),
            )?;
            let pass2_args = build_ffmpeg_args(
                &request.input_path,
                &request.output_path,
                &target_fmt,
                &request.compression_mode,
                &options,
                tp_backend,
                &tp_encoder,
                Some((2, &log_prefix_str, plan)),
            )?;

            let p1 = run_ffmpeg_with_progress(
                &ffmpeg_bin,
                &pass1_args,
                &request.job_id,
                &format!("Pass 1/2 ({tp_encoder} {}k)", plan.video_kbps),
                duration_secs,
                0.0,
                0.5,
                on_progress,
                cancel.clone(),
            )
            .await;

            let res = match p1 {
                Ok(()) => {
                    run_ffmpeg_with_progress(
                        &ffmpeg_bin,
                        &pass2_args,
                        &request.job_id,
                        &format!("Pass 2/2 ({tp_encoder} {}k)", plan.video_kbps),
                        duration_secs,
                        50.0,
                        0.5,
                        on_progress,
                        cancel.clone(),
                    )
                    .await
                }
                Err(err) => Err(err),
            };

            cleanup_two_pass_logs(&log_prefix).await;
            res
        } else {
            let args = build_ffmpeg_args(
                &request.input_path,
                &request.output_path,
                &target_fmt,
                &request.compression_mode,
                &options,
                backend,
                &encoder,
                None,
            )?;
            let stage_label = if matches!(
                request.compression_mode,
                crate::core::job::CompressionMode::Lossless
            ) && !AUDIO_OUTPUT_FORMATS.contains(&target_fmt.as_str())
                && !matches!(target_fmt.as_str(), "gif" | "jpg" | "jpeg" | "webp")
            {
                "Remux (-c:v copy)".to_string()
            } else if AUDIO_OUTPUT_FORMATS.contains(&target_fmt.as_str()) {
                format!("Ekstrak Audio ({})", target_fmt.to_uppercase())
            } else {
                format!("{} ({encoder})", backend.display_name())
            };

            run_ffmpeg_with_progress(
                &ffmpeg_bin,
                &args,
                &request.job_id,
                &stage_label,
                duration_secs,
                0.0,
                1.0,
                on_progress,
                cancel.clone(),
            )
            .await
        };

        if let Err(err) = run_result {
            let _ = tokio::fs::remove_file(&request.output_path).await;
            return Err(err);
        }

        let out_meta = tokio::fs::metadata(&request.output_path)
            .await
            .map_err(|err| JobError::from_io(err, &request.output_path))?;

        Ok(JobResult::from_metrics(
            request.job_id.clone(),
            request.input_path.clone(),
            request.output_path.clone(),
            input_bytes,
            out_meta.len(),
            started.elapsed().as_millis() as u64,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::job::CompressionMode;

    fn mock_hw_report(available_backends: &[HwAccelBackend]) -> VideoHardwareReport {
        let fallback_chain = HwAccelBackend::FALLBACK_CHAIN
            .iter()
            .map(|&backend| {
                let avail = available_backends.contains(&backend);
                let encoders = if avail {
                    [
                        VideoCodec::H264,
                        VideoCodec::Hevc,
                        VideoCodec::Av1,
                        VideoCodec::Vp9,
                    ]
                    .iter()
                    .filter_map(|c| backend.encoder_for_codec(*c))
                    .map(String::from)
                    .collect()
                } else {
                    Vec::new()
                };
                HwBackendStatus {
                    backend,
                    label: backend.display_name().to_string(),
                    available: avail,
                    encoders,
                }
            })
            .collect();

        let active_backend = HwAccelBackend::FALLBACK_CHAIN
            .iter()
            .copied()
            .find(|b| available_backends.contains(b))
            .unwrap_or(HwAccelBackend::Cpu);

        VideoHardwareReport {
            ffmpeg_found: true,
            ffmpeg_path: Some("/usr/bin/ffmpeg".into()),
            binary_source: FfmpegBinarySource::Sidecar,
            version_line: Some("ffmpeg version 7.1".into()),
            lgpl_compliant: true,
            active_backend,
            fallback_chain,
        }
    }

    #[test]
    fn parses_ffmpeg_stderr_progress_fps_and_eta() {
        let line = "frame=  420 fps= 84.5 q=21.0 size=    4096kB time=00:00:30.00 bitrate=1118.4kbits/s speed=2.0x";
        let sample = parse_ffmpeg_stderr_line(line, Some(120.0), Some(15.0))
            .expect("should parse valid ffmpeg status line");

        assert!((sample.current_secs - 30.0).abs() < 0.001);
        assert!((sample.percent - 25.0).abs() < 0.01);
        assert_eq!(sample.fps, Some(84.5));
        assert_eq!(sample.speed, Some(2.0));
        // Remaining 90s at 2.0x speed -> 45s ETA
        assert_eq!(sample.eta_secs, Some(45));
        assert_eq!(format_eta(45), "00:45");
    }

    #[test]
    fn parses_ffmpeg_duration_header() {
        let header = "  Duration: 01:02:03.50, start: 0.000000, bitrate: 4512 kb/s";
        let dur = parse_ffmpeg_duration(header).expect("should parse duration");
        assert!((dur - 3723.5).abs() < 0.001);
    }

    #[test]
    fn hwaccel_fallback_chain_respects_priority_and_codec_support() {
        // NVENC unavailable -> QSV unavailable -> AMF available -> VideoToolbox available -> CPU
        let report = mock_hw_report(&[HwAccelBackend::Amf, HwAccelBackend::Cpu]);
        let (backend, enc) = select_backend_and_encoder(&report, VideoCodec::Hevc, false);
        assert_eq!(backend, HwAccelBackend::Amf);
        assert_eq!(enc, "hevc_amf");

        // VideoToolbox has no AV1 encoder -> falls back to CPU libsvtav1
        let mac_report = mock_hw_report(&[HwAccelBackend::VideoToolbox, HwAccelBackend::Cpu]);
        let (av1_backend, av1_enc) = select_backend_and_encoder(&mac_report, VideoCodec::Av1, false);
        assert_eq!(av1_backend, HwAccelBackend::Cpu);
        assert_eq!(av1_enc, "libsvtav1");
    }

    #[test]
    fn enforces_hwaccel_output_format_when_gpu_filter_active() {
        let opts = VideoEngineOptions {
            scale_height: Some(1080),
            use_gpu_filters: true,
            ..Default::default()
        };
        let args = build_ffmpeg_args(
            "in.mov",
            "out.mp4",
            "mp4",
            &CompressionMode::VisuallyLossless { quality: 84 },
            &opts,
            HwAccelBackend::Nvenc,
            "h264_nvenc",
            None,
        )
        .expect("should build NVENC args with GPU filter");

        let hw_pos = args.iter().position(|a| a == "-hwaccel").expect("-hwaccel");
        let fmt_pos = args
            .iter()
            .position(|a| a == "-hwaccel_output_format")
            .expect("mandatory -hwaccel_output_format");
        let input_pos = args.iter().position(|a| a == "-i").expect("-i");

        assert!(hw_pos < input_pos);
        assert!(fmt_pos < input_pos);
        assert_eq!(args[fmt_pos + 1], "cuda");
        assert!(args.iter().any(|a| a == "scale_cuda=-2:1080"));
    }

    #[test]
    fn forbids_crf_zero_and_routes_h264_10bit_to_hevc_main10() {
        let bad_opts = VideoEngineOptions {
            crf: Some(0),
            ..Default::default()
        };
        let err = build_ffmpeg_args(
            "in.mp4",
            "out.mp4",
            "mp4",
            &CompressionMode::VisuallyLossless { quality: 84 },
            &bad_opts,
            HwAccelBackend::Cpu,
            "libx264",
            None,
        )
        .expect_err("CRF 0 must be rejected");
        assert!(matches!(err, JobError::InvalidConfiguration { .. }));

        // H.264 10-bit is forbidden -> must resolve to HEVC Main 10
        let codec = resolve_effective_codec("mp4", Some(VideoCodec::H264), true);
        assert_eq!(codec, VideoCodec::Hevc);

        let ten_bit_opts = VideoEngineOptions {
            codec: Some(VideoCodec::H264),
            bit_depth_10: true,
            ..Default::default()
        };
        let args = build_ffmpeg_args(
            "in.mov",
            "out.mp4",
            "mp4",
            &CompressionMode::VisuallyLossless { quality: 84 },
            &ten_bit_opts,
            HwAccelBackend::Cpu,
            "libx265",
            None,
        )
        .expect("HEVC Main 10 args should build");
        assert!(args.windows(2).any(|w| w == ["-profile:v", "main10"]));
        assert!(args.windows(2).any(|w| w == ["-pix_fmt", "yuv420p10le"]));
    }

    #[test]
    fn builds_remux_and_two_pass_target_size_args() {
        let remux_opts = VideoEngineOptions {
            strip_metadata: true,
            compress_audio_on_remux: true,
            ..Default::default()
        };
        let remux_args = build_ffmpeg_args(
            "clip.mkv",
            "clip.mp4",
            "mp4",
            &CompressionMode::Lossless,
            &remux_opts,
            HwAccelBackend::Cpu,
            "libx264",
            None,
        )
        .expect("remux args");
        assert!(remux_args.windows(2).any(|w| w == ["-c:v", "copy"]));
        assert!(remux_args.windows(2).any(|w| w == ["-map_metadata", "-1"]));
        assert!(remux_args.windows(2).any(|w| w == ["-c:a", "aac"]));

        // Two-pass target size: 25 MB for 120s video
        let plan = compute_two_pass_bitrates(25 * 1024 * 1024, 120.0).expect("bitrate plan");
        assert!(plan.video_kbps > 1000);
        let p1 = build_ffmpeg_args(
            "clip.mov",
            "clip.mp4",
            "mp4",
            &CompressionMode::TargetSize {
                target_bytes: 25 * 1024 * 1024,
            },
            &VideoEngineOptions::default(),
            HwAccelBackend::Cpu,
            "libx264",
            Some((1, "/tmp/passlog", plan)),
        )
        .expect("pass 1 args");
        assert!(p1.windows(2).any(|w| w == ["-pass", "1"]));
        assert!(p1.windows(2).any(|w| w == ["-f", "null"]));
    }
}
