# Skill: FFmpeg Sidecar & GPU Hardware Acceleration

## Rules
1. **Tauri Sidecar (`externalBin`) + External Binary Detection**:
   - Configure FFmpeg in `src-tauri/tauri.conf.json` under `bundle.externalBin` (`["binaries/ffmpeg"]`) using Tauri's target-triple naming convention (`ffmpeg-<target-triple>[.exe]`, e.g. `ffmpeg-x86_64-pc-windows-msvc.exe`, `ffmpeg-aarch64-apple-darwin`, `ffmpeg-x86_64-unknown-linux-gnu`).
   - Support optional user-provided external FFmpeg binary path or system `PATH` fallback when sidecar is absent.
   - Never commit raw FFmpeg binaries into Git; keep `src-tauri/binaries/*` ignored in `.gitignore` (except `.gitkeep`).

2. **LGPL Compliance**:
   - Ship only LGPL-compatible FFmpeg builds as sidecar, or let the user supply their own external FFmpeg binary.
   - Never statically link GPL encoders (`libx264`/`libx265`) into a proprietary distributed binary; invoke FFmpeg strictly as an external process and prefer LGPL-safe encoders (`libopenh264`, `libsvtav1`, `libvpx-vp9`, hardware encoders) when GPL encoders are absent.

3. **Startup HWAccel Probing & Auto-Fallback Chain**:
   - Probe hardware acceleration once at startup (cached, re-probable when custom binary changes) in strict priority order:
     `NVENC -> QSV -> AMF -> VideoToolbox -> VAAPI -> CPU`
   - Validate both hwaccel availability and encoder readiness so missing drivers or unsupported codecs gracefully fall back down the chain to CPU.

4. **Mandatory `-hwaccel_output_format` for GPU Filters**:
   - Whenever a GPU filter graph is active (e.g., `scale_cuda`, `scale_qsv`, `scale_vaapi`, `hwupload`), `-hwaccel_output_format <fmt>` (`cuda`, `qsv`, `d3d11`, `videotoolbox`, `vaapi`) MUST be emitted before `-i` to keep frames in VRAM and avoid implicit GPU-to-CPU-to-GPU copy stalls.

5. **Strict Encoding Guardrails**:
   - **NEVER use CRF 0** (`-crf 0` produces lossless multi-gigabyte bitstreams and breaks web/hardware decoders). Clamp Visually Lossless H.264 to CRF `17-18` (and HEVC/AV1 perceptual equivalents).
   - **NEVER encode H.264 10-bit (`high10`)** — hardware decoders and browsers reject it. Always route 10-bit output to **HEVC Main 10** (`-profile:v main10`, `yuv420p10le` / `p010le`).

6. **3 Video Compression Modes**:
   - **Remux / Stream Copy**: `-c:v copy` with `-map_metadata -1` and optional audio compression without re-encoding video.
   - **Visually Lossless (Default)**: H.264 CRF 17-18 or HEVC equivalent with GPU fallback.
   - **Target Web Size**: Automated two-pass bitrate encoding computed from probed duration and target MB, cleaning up temporary pass logs on completion or cancellation.

7. **Real-Time Progress & Zero-Zombie Cancellation**:
   - Parse FFmpeg `stderr` stream (`\r` and `\n` delimited) in real time to emit percent, `fps`, and `ETA` over `tauri::ipc::Channel`.
   - Spawn with `kill_on_drop(true)` and on `CancellationToken::cancelled()`, immediately call `child.kill().await` + `child.wait().await` to reap the process with zero zombie processes, then remove partial output artifacts.
