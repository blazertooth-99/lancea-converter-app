# Skill: Offline AI ONNX Runtime, Background Removal & Upscaler

## Rules
1. **Execution Provider (EP) Priority & `ORT_STRATEGY=system`**:
   - Configure `ort` with `ORT_STRATEGY=system` (dynamic/system ONNX Runtime loading rather than statically embedding multi-hundred-MB runtimes into the binary).
   - Register Execution Providers in strict OS-native priority order with automatic CPU fallback:
     - **Windows**: `DirectML -> CUDA -> CPU`
     - **macOS**: `CoreML (MLProgram) -> CPU`
     - **Linux**: `CUDA -> OpenVINO -> MIGraphX -> CPU`
   - Run all AI inference strictly on `gpu_ai_pool` (concurrency `1`) so VRAM is never oversubscribed.

2. **Offline Model Manager & Mandatory SHA-256 Verification**:
   - Download ONNX model packages one time into the local app data directory with streaming progress over `tauri::ipc::Channel`.
   - Verify the downloaded file's SHA-256 digest against the pinned manifest checksum BEFORE moving it into active model storage. Delete any mismatched/corrupt `.part` file immediately.
   - Once stored and verified, all inference MUST run 100% offline with zero network calls.
   - Never commit `.onnx`, `.param`, or `.bin` model weights to Git (keep them in `.gitignore`).

3. **Commercial-Safe Model Licensing ONLY**:
   - Permit ONLY commercially safe open-source models (`MIT` or `Apache-2.0`):
     - Fast / CPU-friendly preset: `IS-Net` (`Apache-2.0`), `BiRefNet-general-lite` (`MIT`).
     - Studio / High-accuracy GPU preset: `BiRefNet v1` (`MIT`), `BEN2_Base` (`MIT`).
   - Strictly FORBID non-commercial (`CC-BY-NC`) models (never include or reference restricted non-commercial segmentation weights).

4. **RAW & Multi-Format Input Pre-Decode**:
   - Background removal must accept `.jpg`, `.png`, `.webp`, `.heic`, `.tiff`, and camera RAW formats (`.arw`, `.cr2`, `.cr3`, `.nef`, `.raf`, `.dng`, `.orf`, `.rw2`, `.pef`, `.iiq`) via Task 3 `rawler` pre-decode.

5. **Smart Canvas Post-Processing**:
   - Support transparent RGBA export (`.png` / `.webp`), solid color fill, passport red/blue backgrounds, linear gradients, custom background images, auto-trim transparent margins, uniform padding, and anti-aliased corner radius — paired with `BeforeAfterSlider.svelte`.

6. **VRAM-Safe Upscaler Tiling (`realesrgan-ncnn-vulkan`)**:
   - Integrate `realesrgan-ncnn-vulkan` as an optional external/sidecar binary for 2x and 4x upscaling & restoration.
   - Always pass an explicit VRAM-safe tile size (`-t <64..=512>`, default `256`) so 4K/RAW inputs never trigger GPU OOM crashes, and reap child processes immediately (`kill()` + `wait()`) on cancellation.
