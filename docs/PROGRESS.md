# Project Progress — Lancea Converter

## Task Checklist

- [x] **Task 1 — Core Skills Setup, Tauri v2 + SvelteKit Foundation & Batch Queue**
  - `.agent/skills/` (`skill-tauri.md`, `skill-ui.md`, `skill-gsap.md`, `skill-caveman.md`, `skill-antislop.md`)
  - Tauri v2 + SvelteKit (`@sveltejs/adapter-static`, `ssr = false`)
  - Uniform Rust contracts (`ConverterEngine`, `JobRequest`, `JobResult`, `JobError`, `CompressionMode`, `Channel<JobProgressEvent>`)
  - Dual async worker pools (`cpu_pool` adaptive + `gpu_ai_pool` concurrency 1)
  - Zero-DB storage (`tauri-plugin-store` JSON + IndexedDB)
  - Main desktop UI shell with GSAP motion, batch queue, cancel buttons, and total space-savings calculator

- [x] **Task 2 — Web Image Engine, 3-Mode Compression, Thumbnail & Vector**
  - `.agent/skills/skill-image-web.md` & `.agent/skills/skill-tracker-git.md`
  - Multi-format raster conversion:
    - Inputs: `.png`, `.jpg`, `.jpeg`, `.heic`, `.heif`, `.bmp`, `.tiff`, `.tif`, `.gif`, `.webp`, `.jxl`
    - Outputs: `.webp` (lossy & lossless), `.avif`, `.jxl` (including reversible JPEG lossless archival), `.jpg` (MozJPEG progressive), `.png` (OxiPNG / PNG8 `imagequant`), `.tiff`, `.heic`
  - 3 Compression Modes:
    - Lossless (`oxipng`, MozJPEG lossless Huffman/metadata strip, reversible JPG -> JXL)
    - Visually Lossless (default perceptual quality)
    - Target Web Size (binary search quality + `imagequant` PNG8)
  - Mandatory Size Guardrail: preserves original file & reports `alreadyOptimal: true` ("Sudah Optimal") when output >= input
  - Fast shrink-on-load thumbnails via `libvips::ops::thumbnail` + IndexedDB cache
  - Responsive `srcset` pack (`480w`, `768w`, `1280w`, `1920w` in WebP/AVIF) + copy-ready `<picture>` HTML snippet
  - Multi-size Web Icon Pack generator + `<link>` HTML tags
  - Bidirectional Raster <-> Vector (`vtracer` color SVG & `resvg` HiDPI rasterization)

- [x] **Task 3 — Photography RAW Engine, Metadata Privacy & Before/After Preview**
  - `.agent/skills/skill-raw-metadata.md`
  - Cross-brand RAW decoding via `rawler`: `.arw`, `.cr2`, `.cr3`, `.nef`, `.raf`, `.dng`, `.orf`, `.rw2`, `.pef`, `.iiq` with White Balance (`AsShot`, `Auto`, `Daylight`) & ICC profiles (`sRGB`, `Display P3`, `AdobeRGB`), outputting `.jpg`, `.png`, `.tiff` (8/16-bit), `.webp`, `.avif`, `.jxl`, `.heic`
  - Instant RAW gallery preview via `unpack_thumb` (`jpeg_preview` / `thumbnail_image`) without full demosaicing
  - Exiv2 (`rexiv2`) metadata inspector & privacy stripper (zero GPL ExifTool): bit-perfect lossless JPEG APP1/APP13/COM surgery + tag whitelist (`-Copyright`, `-CreateDate`)
  - Tauri custom async URI protocol (`lancea-preview://`) for zero-IPC-bottleneck local image streaming
  - Reusable GSAP-animated `BeforeAfterSlider.svelte` for Photography, Web, and AI

- [x] **Task 4 — Video & Audio Engine with GPU HWAccel Auto-Fallback**
  - `.agent/skills/skill-ffmpeg-gpu.md`
  - Tauri `externalBin` sidecar configuration (`binaries/ffmpeg` with target-triple suffix, ignored in `.gitignore`) + optional external FFmpeg binary & system `PATH` detection with LGPL compliance check
  - Startup hardware acceleration probing with strict auto-fallback chain: `NVENC -> QSV -> AMF -> VideoToolbox -> VAAPI -> CPU`
  - Complete video/audio/animation/frame conversion:
    - Video inputs: `.mp4`, `.mkv`, `.mov` (incl. ProRes), `.avi`, `.mts`, `.m2ts`, `.webm`, `.flv`
    - Video/animation outputs: `.mp4` (H.264/H.265/AV1), `.mkv`, `.mov`, `.webm` (VP9/AV1), `.gif`, animated `.webp`
    - Audio extraction: `.mp3`, `.aac`, `.wav`, `.flac`, `.opus`
    - Frame/thumbnail extraction: `.jpg`, `.webp`
  - 3 Video Compression Modes:
    - Remux / Stream Copy (`-c:v copy`, `-map_metadata -1`, optional audio compression)
    - Visually Lossless (default H.264 CRF 17–18 / HEVC equivalent, mandatory `-hwaccel_output_format` for GPU filters, forbids CRF 0 & H.264 10-bit by routing to HEVC Main 10)
    - Target Web Size (automated two-pass bitrate encoding from probed duration & target MB)
  - Real-time FFmpeg `stderr` parser streaming percent, `fps`, and `ETA` over `tauri::ipc::Channel` (`JobProgressEvent::VideoProgress`), with immediate `kill()` + `wait()` reaping on cancellation (zero zombie processes)
  - `VideoToolsPanel.svelte` with live GPU fallback chain telemetry, codec/10-bit/GPU-filter/frame controls, and optional external FFmpeg path

- [x] **Task 5 — Offline AI Model Manager, Background Removal & Upscaler**
  - `.agent/skills/skill-ai-onnx.md`
  - Offline ONNX Model Manager (`engines/ai/models.rs`): one-time streaming download with `tauri::ipc::Channel` progress & mandatory SHA-256 verification before committing to local storage; 100% offline inference thereafter; strictly commercial-safe (`MIT` / `Apache-2.0`) manifest only
  - `ort` (`ORT_STRATEGY=system`) serialized on `gpu_ai_pool` (concurrency 1) with OS-native EP priority: DirectML -> CUDA -> CPU (Windows), CoreML MLProgram -> CPU (macOS), CUDA -> OpenVINO -> MIGraphX -> CPU (Linux)
  - Background Removal (`engines/ai/bg_remove.rs`) with 2 commercial-safe presets: Mode Cepat (`IS-Net` Apache-2.0, `BiRefNet-general-lite` MIT) and Mode Studio (`BiRefNet v1` MIT, `BEN2_Base` MIT), accepting `.jpg`, `.png`, `.webp`, `.heic`, `.tiff`, and camera RAW (via Task 3 `rawler` pre-decode)
  - Smart Canvas (`engines/ai/canvas.rs` + `AiStudioPanel.svelte` + `BeforeAfterSlider.svelte`): transparent RGBA export, solid color, passport red/blue, linear gradient, custom background image, auto-trim transparent margins, padding, and corner radius
  - Optional `realesrgan-ncnn-vulkan` sidecar (`engines/ai/upscaler.rs`) for 2x / 4x AI upscaling & restoration with mandatory VRAM-safe tiling (`-t 64..=512`, default `256`) and zero-zombie cancellation

- [x] **Task 6 — Offline Interactive PDF Editor & PDF Structure Toolkit**
  - `.agent/skills/skill-pdf-offline.md`
  - Embedded `@embedpdf/viewer-svelte` (Apache-2.0 WASM) in `src/lib/features/doc/pdf-editor/` with full editing tools: free text, highlight, underline, ink/coloring, shapes, stamps, comments/sticky notes, signatures, and permanent redaction (rewrite mode)
  - 100% Offline compliance: bundled local fallback & signature fonts in `static/fonts/` (zero external CDN), strict offline CSP in `src-tauri/tauri.conf.json`, `application/pdf` streaming via `lancea-preview://`, and `signedDocumentPolicy: 'protect'` (incremental save preserving existing digital signatures)
  - QPDF / pdfcpu (Apache-2.0) sidecar toolkit (`src-tauri/src/engines/pdf.rs`): Merge, Split (page ranges), Rotate (`90°`/`180°`/`270°`), Encrypt/Decrypt AES-256, and Linearize (Fast Web View)
  - 2-Layer PDF Compression (`PdfDocumentEngine`): Layer 1 QPDF object-stream & flate optimization + Layer 2 `pdfcpu` internal image/resource optimization, with mandatory size guardrail (`already_optimal` preserves original file if output >= input)

- [x] **Task 7 — Office Converter, Typst, Dual Offline OCR & Table Extractor**
  - `.agent/skills/skill-office-ocr.md`
  - LibreOffice Headless orchestrator (`src-tauri/src/engines/doc.rs`) covering Word/Markup (`.docx`, `.doc`, `.odt`, `.rtf`, `.txt`, `.html`, `.pdf` <-> `.pdf`, `.docx`, `.odt`, `.rtf`, `.txt`, `.html`, `.epub`), Spreadsheets (`.xlsx`, `.xls`, `.ods`, `.csv`, `.tsv` -> `.pdf`, `.xlsx`, `.ods`, `.csv`), and Presentations (`.pptx`, `.ppt`, `.odp` -> `.pdf` & slide images `.png`/`.jpg`/`.webp`)
  - Mandatory production safeguards: unique `-env:UserInstallation=file:///...` per process, strict `tokio` timeout + `kill()`, explicit output existence & non-empty verification, `--infilter=writer_pdf_import` for `.pdf` -> `.docx`, and metric-compatible font check (`Carlito`, `Caladea`, `Liberation`) with subtle UI warning
  - Native Markdown (`.md`) -> `.pdf` via Typst (Apache-2.0) without Pandoc
  - Dual Offline OCR (`src-tauri/src/engines/ocr.rs`): Tesseract (`ind+eng` clean scans) vs RapidOCR via `ort` (noisy/low-res scans) for Searchable PDF, `.txt`, and `.md`
  - Optional MIT PDF Table Extractor sidecar interface (`pdfplumber` / `docling`) -> `.xlsx`/`.csv`
  - Zero GPL/AGPL dependencies (no PyMuPDF, no pdf2docx, no Pandoc)

- [x] **Task 8 — Watch Folder, Presets, Offline CSP Audit & License Compliance Build (`v1.0.0`)**
  - `.agent/skills/skill-release-compliance.md`
  - Watch Folder (`src-tauri/src/core/watcher.rs` using `notify` v7): monitors user-chosen folders, enforces file-stability debouncing (`wait_until_file_stable`), ignores `.lancea.part` / output suffixes to prevent loops, and emits `watch-folder-file` events for automatic conversion
  - Preset Manager (`src/lib/features/settings/PresetManager.svelte`): create, edit, delete, apply, export JSON, and import JSON presets across all 5 categories + OS "Open With" file associations (`bundle.fileAssociations` + `take_open_with_files`)
  - Locked 100% offline WebView CSP in `src-tauri/tauri.conf.json` (`object-src 'none'`, zero external URLs) + clean child-process & watcher shutdown on `RunEvent::ExitRequested` / `RunEvent::Exit`
  - `THIRD_PARTY_LICENSES.md`, in-app "Tentang & Lisensi" (`AboutLicensesPanel.svelte`), and GitHub `README.md`

## Registered Crates & Packages (Task 1 – Task 8)
- Core: `tauri`, `tauri-plugin-store`, `tauri-plugin-dialog`, `tokio`, `tokio-util`, `async-trait`, `serde`, `serde_json`, `thiserror`, `uuid`, `notify`
- Web Image & Vector: `libvips` (`libheif`, `libjxl`, `libwebp`), `oxipng`, `imagequant` (pngquant), `png`, `mozjpeg`, `vtracer`, `resvg`, `base64`
- Photography RAW & Metadata: `rawler`, `rexiv2` (Exiv2 — no GPL ExifTool)
- Video & Audio: FFmpeg LGPL sidecar (`externalBin`) / user-provided binary via `tokio::process::Command` (zero zombie reaping)
- Offline AI Studio: `ort` (`ORT_STRATEGY=system`), `ndarray`, `sha2`, `reqwest` (`rustls-tls`, `stream`), `futures-util`, `image`, plus optional `realesrgan-ncnn-vulkan` sidecar
- Offline PDF Editor & Toolkit: `@embedpdf/viewer-svelte` (Apache-2.0 WASM), local `static/fonts/`, QPDF & `pdfcpu` sidecar (Apache-2.0)
- Office, Typst & Offline OCR: `ort` (ONNX Runtime for RapidOCR), external/portable LibreOffice Headless (MPL-2.0), Typst (Apache-2.0), Tesseract (Apache-2.0), optional MIT `pdfplumber`/`docling` sidecar
