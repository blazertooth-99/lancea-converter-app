# Changelog

All notable changes to **Lancea Converter** will be documented in this file.

## [1.0.0] - 2026-12-17

### Added — Task 8 (Watch Folder, Presets, Offline CSP Audit & License Compliance)
- Added `.agent/skills/skill-release-compliance.md`.
- Implemented `src-tauri/src/core/watcher.rs` (`WatchFolderManager` via `notify` v7) with file-stability debouncing (`wait_until_file_stable`), loop prevention (`should_ignore_path` for `.lancea.part` and output suffixes), and unit tests.
- Added OS "Open With" file associations (`bundle.fileAssociations` in `src-tauri/tauri.conf.json` + `take_open_with_files` startup args handler) and clean shutdown reaping (`RunEvent::ExitRequested` / `RunEvent::Exit` stopping all watchers and cancelling active jobs).
- Locked strict 100% offline WebView CSP in `src-tauri/tauri.conf.json` (`object-src 'none'`, `base-uri 'self'`, zero external URLs) and bumped release version to `1.0.0`.
- Built `src/lib/features/settings/` (`SettingsModal.svelte`, `WatchFolderPanel.svelte`, `PresetManager.svelte` with JSON export/import, `AboutLicensesPanel.svelte`) and wired `Ctrl+,` / Sidebar button.
- Created `THIRD_PARTY_LICENSES.md` and updated `README.md` with full feature, architecture, offline CSP, and license documentation.

### Added — Task 7 (Office Converter, Typst, Dual Offline OCR & Table Extractor)
- Added `.agent/skills/skill-office-ocr.md`.
- Implemented `src-tauri/src/engines/doc.rs` (`OfficeDocEngine`):
  - LibreOffice Headless orchestrator for Word/Markup, Spreadsheets, and Presentations (including slide -> image rendering) with unique per-process `-env:UserInstallation=file:///...`, strict timeout + `kill()`, explicit output existence/non-empty verification, `--infilter=writer_pdf_import` for `.pdf` -> `.docx`, and metric-compatible font check (`Carlito`, `Caladea`, `Liberation`).
  - Native Markdown (`.md`) -> `.pdf` compilation via Typst (Apache-2.0) without Pandoc.
  - Optional MIT PDF Table Extractor sidecar interface (`pdfplumber` / `docling`) -> `.xlsx`/`.csv`.
  - Unit tests covering unique `-env:UserInstallation` isolation, `--infilter=writer_pdf_import`, Markdown -> Typst conversion, format routing, and timeout process termination.
- Implemented `src-tauri/src/engines/ocr.rs` for Dual Offline OCR: Tesseract (`ind+eng` clean scans) vs RapidOCR via `ort` ONNX Runtime (noisy/low-res scans) supporting Searchable PDF, `.txt`, and `.md` output.
- Added `src/lib/features/doc/DocToolsPanel.svelte` with metric font warning, runtime status badges, Dual OCR toggle, and PDF Table Extractor controls.

### Added — Task 6 (Offline Interactive PDF Editor & PDF Structure Toolkit)
- Added `.agent/skills/skill-pdf-offline.md` documenting `@embedpdf/viewer-svelte` WASM, local `static/fonts/` bundling, strict offline CSP, incremental save, and QPDF/pdfcpu sidecar usage.
- Embedded `@embedpdf/viewer-svelte` (Apache-2.0) in `src/lib/features/doc/pdf-editor/` (`OfflinePdfEditor.svelte`, `DocPdfPanel.svelte`, `offline-config.ts`) with free text, highlight, underline, ink/coloring, shapes, stamps, comments/sticky notes, signatures, and permanent redaction (rewrite mode).
- Bundled local fallback & signature `.ttf` fonts in `static/fonts/` with zero external CDN URLs, enforced strict offline CSP in `src-tauri/tauri.conf.json`, enabled `application/pdf` streaming in `lancea-preview://`, and configured `signedDocumentPolicy: 'protect'` for incremental save.
- Implemented `src-tauri/src/engines/pdf.rs` (`PdfDocumentEngine` + QPDF/pdfcpu toolkit): Merge, Split, Rotate (`90°`/`180°`/`270°`), Encrypt/Decrypt AES-256, Linearize (Fast Web View), and 2-Layer PDF Compression (QPDF structural optimization + `pdfcpu` internal image/resource optimization) with mandatory size guardrail (`already_optimal`) and unit tests.

### Added — Task 5 (Offline AI Model Manager, Background Removal & Upscaler)
- Added `.agent/skills/skill-ai-onnx.md` documenting `ort` EP priority, `ORT_STRATEGY=system`, mandatory SHA-256 verification, commercial-safe (`MIT`/`Apache-2.0`) model policy, and VRAM-safe upscaler tiling.
- Implemented `src-tauri/src/engines/ai/` (`AiStudioEngine` running strictly on `gpu_ai_pool` concurrency 1):
  - `models.rs`: Offline Model Manager with one-time streaming download (`tauri::ipc::Channel`), mandatory SHA-256 digest verification, and curated commercial-safe models (`IS-Net` Apache-2.0, `BiRefNet-general-lite` MIT, `BiRefNet v1` MIT, `BEN2_Base` MIT) plus unit tests.
  - `runtime.rs`: `ort` (`ORT_STRATEGY=system`) Execution Provider priority chain (`DirectML -> CUDA -> CPU` on Windows, `CoreML MLProgram -> CPU` on macOS, `CUDA -> OpenVINO -> MIGraphX -> CPU` on Linux).
  - `bg_remove.rs`: 100% offline ONNX Background Removal supporting `.jpg`, `.png`, `.webp`, `.heic`, `.tiff`, and camera RAW (via Task 3 `rawler` pre-decode).
  - `canvas.rs`: Smart Canvas post-cutout engine supporting transparent RGBA `.png`/`.webp`, solid color, passport red/blue, linear gradient, custom background image, auto-trim transparent margins, padding, and corner radius.
  - `upscaler.rs`: Optional `realesrgan-ncnn-vulkan` sidecar integration for 2x/4x upscaling & restoration with mandatory VRAM-safe tiling (`-t 64..=512`, default `256`) and zero-zombie cancellation.
- Added `src/lib/features/ai/AiStudioPanel.svelte` with Offline Model Manager UI, Smart Canvas controls wired to `BeforeAfterSlider.svelte`, and Real-ESRGAN 2x/4x upscaler settings.

### Added — Task 4 (Video & Audio Engine with GPU HWAccel Auto-Fallback)
- Added `.agent/skills/skill-ffmpeg-gpu.md` documenting sidecar `externalBin`, HWAccel probing, mandatory `-hwaccel_output_format` for GPU filters, CRF 0 & H.264 10-bit prohibitions, and LGPL compliance.
- Configured `bundle.externalBin: ["binaries/ffmpeg"]` in `src-tauri/tauri.conf.json`, added `src-tauri/binaries/.gitkeep`, and updated `.gitignore` so raw FFmpeg binaries are never staged.
- Implemented `src-tauri/src/engines/video.rs` (`VideoAudioEngine`):
  - Sidecar target-triple resolution + optional custom external FFmpeg binary & system `PATH` fallback, with startup GPU HWAccel probing (`NVENC -> QSV -> AMF -> VideoToolbox -> VAAPI -> CPU`).
  - Full video/audio/animation/frame support: inputs `.mp4`, `.mkv`, `.mov` (incl. ProRes), `.avi`, `.mts`, `.m2ts`, `.webm`, `.flv`; outputs `.mp4` (H.264/H.265/AV1), `.mkv`, `.mov`, `.webm` (VP9/AV1), `.gif`, animated `.webp`, audio extraction `.mp3`/`.aac`/`.wav`/`.flac`/`.opus`, and frame extraction `.jpg`/`.webp`.
  - 3 compression modes: Remux (`-c:v copy` + metadata strip + optional audio compression), Visually Lossless (H.264 CRF 17–18 / HEVC equivalent, mandatory `-hwaccel_output_format` for GPU filters, forbids CRF 0 & routes 10-bit H.264 to HEVC Main 10), and Target Web Size (automated two-pass bitrate encoding by target MB).
  - Real-time FFmpeg `stderr` progress parser streaming percent, `fps`, and `ETA` over `tauri::ipc::Channel` (`JobProgressEvent::VideoProgress`) with immediate `kill()` + `wait()` child reaping on cancel (zero zombie processes) and unit tests.
- Added `src/lib/features/video/VideoToolsPanel.svelte`, Video & Audio category workspace, live FPS/ETA indicators in `QueueItemRow.svelte`, and MB target-size controls.

### Added — Task 3 (Photography RAW Engine, Metadata Privacy & Before/After Preview)
- Added `.agent/skills/skill-raw-metadata.md`.
- Implemented `src-tauri/src/engines/raw.rs` (`RawPhotoEngine`) using `rawler` for cross-brand RAW formats (`.arw`, `.cr2`, `.cr3`, `.nef`, `.raf`, `.dng`, `.orf`, `.rw2`, `.pef`, `.iiq`), white balance calibration, ICC color spaces (`sRGB`, `Display P3`, `AdobeRGB`), 8/16-bit TIFF and web outputs, plus instant `unpack_thumb` preview extraction without full demosaicing.
- Implemented `src-tauri/src/engines/metadata.rs` using Exiv2 (`rexiv2`, no GPL ExifTool) for EXIF/GPS/IPTC/XMP inspection, bit-perfect lossless JPEG APP1/APP13/COM segment surgery, and whitelisted tag preservation (`-Copyright`, `-CreateDate`).
- Implemented `src-tauri/src/core/preview_protocol.rs` registering Tauri v2 custom async URI protocol `lancea-preview://` to stream local images and RAW embedded thumbnails directly without raw-byte `invoke()` transfers.
- Built reusable GSAP `BeforeAfterSlider.svelte` (Fotografi, Web, AI) and `src/lib/features/photo/PhotoToolsPanel.svelte`.

### Added — Task 2 (Web Image Engine, 3-Mode Compression, Thumbnail & Vector)
- Added `.agent/skills/skill-image-web.md` and `.agent/skills/skill-tracker-git.md`.
- Implemented `src-tauri/src/engines/image.rs` (`WebImageEngine`) with persistent `libvips` initialization, shrink-on-load thumbnails, `oxipng`, `imagequant` (PNG8), and `mozjpeg`:
  - Input support: `.png`, `.jpg`, `.jpeg`, `.heic`, `.heif`, `.bmp`, `.tiff`, `.tif`, `.gif`, `.webp`, `.jxl`.
  - Output support: `.webp` (lossy/lossless), `.avif`, `.jxl` (including reversible JPEG archival), `.jpg` (MozJPEG progressive), `.png` (OxiPNG / PNG8), `.tiff`, `.heic`.
  - 3 compression modes: Lossless, Visually Lossless (default), and Target Web Size (binary search quality + PNG8).
  - Mandatory output-size guardrail (`already_optimal`) preserving original bytes and surfacing "Sudah Optimal" in UI, covered by unit tests.
  - Responsive `srcset` pack generator (`480w`, `768w`, `1280w`, `1920w` in WebP/AVIF) with `<picture>` HTML snippet and multi-size Web Icon Pack generator.
- Implemented `src-tauri/src/engines/vector.rs` (`VectorEngine`) for bidirectional Raster -> color `.svg` (`vtracer`) and `.svg` -> HiDPI `.png`/`.webp`/`.jpg` (`resvg`), plus request-aware engine routing.
- Added `src/lib/features/web/WebToolsPanel.svelte`, IndexedDB thumbnail hydration, KB target-size control, and "Sudah Optimal" badge in `QueueItemRow.svelte`.
- Added `docs/PROGRESS.md` and `docs/STRUCTURE.md`.

### Added — Task 1 (Core Skills, Tauri v2 + SvelteKit Foundation & Batch Queue)
- Created core engineering skills in `.agent/skills/` (`skill-tauri.md`, `skill-ui.md`, `skill-gsap.md`, `skill-caveman.md`, `skill-antislop.md`).
- Initialized Tauri v2 + SvelteKit (Svelte 5, `@sveltejs/adapter-static`, `ssr = false`, Tailwind CSS, GSAP).
- Implemented uniform Rust job contracts, dual async worker pools (`cpu_pool` + `gpu_ai_pool`), path-only IPC with `tauri::ipc::Channel`, Zero-DB storage (`tauri-plugin-store` + IndexedDB), and desktop batch queue shell.
