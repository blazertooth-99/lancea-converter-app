# Lancea Converter

**Offline Desktop Converter Personal Assist** — Fast, local-first batch media, RAW photography, AI studio, video, and document converter built with **Tauri v2**, **Rust (Tokio)**, and **SvelteKit (Svelte 5)**.

Zero cloud uploads. Zero database servers. Strictly offline runtime CSP.

---

## Features

- **Fotografi & Metadata Privacy**
  - Cross-brand camera RAW decoding (`.arw`, `.cr2`, `.cr3`, `.nef`, `.raf`, `.dng`, `.orf`, `.rw2`, `.pef`, `.iiq`) via `rawler` with White Balance & ICC profile calibration (`sRGB`, `Display P3`, `AdobeRGB`), outputting `.jpg`, `.png`, `.tiff` (8/16-bit), `.webp`, `.avif`, `.jxl`, `.heic`.
  - Instant RAW gallery previews via `unpack_thumb` streamed over Tauri custom async URI protocol (`lancea-preview://`) without full demosaicing.
  - Exiv2 EXIF/GPS/IPTC/XMP inspector & bit-perfect lossless JPEG APP1/APP13/COM privacy stripper with tag whitelisting (`-Copyright`, `-CreateDate`).
- **Web Image & Vector Engine**
  - Multi-format raster conversion (`.png`, `.jpg`, `.heic`, `.heif`, `.bmp`, `.tiff`, `.gif`, `.webp`, `.jxl` -> `.webp`, `.avif`, `.jxl`, `.jpg` MozJPEG, `.png` OxiPNG/PNG8 `imagequant`, `.tiff`, `.heic`).
  - 3 compression modes: **Lossless**, **Visually Lossless**, and **Target Web Size** (binary search + PNG8).
  - Mandatory output-size guardrail (**"Sudah Optimal"** preserves original bytes if re-encoded output is not smaller).
  - Shrink-on-load thumbnails (`libvips::ops::thumbnail`), responsive `srcset` (`480w`–`1920w`) + `<picture>` HTML snippet generator, multi-size Web Icon Pack, and bidirectional Raster ↔ Vector (`vtracer` & `resvg`).
- **Video & Audio (FFmpeg LGPL + GPU HWAccel)**
  - Startup GPU fallback probe (`NVENC -> QSV -> AMF -> VideoToolbox -> VAAPI -> CPU`), real-time FPS & ETA progress streaming, Remux (`-c:v copy`), Visually Lossless CRF, and 2-Pass Target Web MB mode.
- **AI Studio (100% Offline ONNX)**
  - Serialized `gpu_ai_pool` (`concurrency = 1`) using `ort` (`DirectML`/`CUDA`/`CoreML`/`OpenVINO`/`CPU`), SHA-256 verified model manager (`IS-Net`, `BiRefNet`, `BEN2`), Smart Canvas (transparent, passport red/blue, gradients, auto-trim, padding, radius), and optional Real-ESRGAN `2x`/`4x` upscaling.
- **Dokumen, PDF Editor, Typst & Dual Offline OCR**
  - Embedded `@embedpdf/viewer-svelte` WASM editor (annotations, signatures, permanent redaction, incremental save) + QPDF/pdfcpu toolkit (merge, split, rotate, AES-256 encrypt/decrypt, linearize, 2-layer compression).
  - LibreOffice Headless orchestrator (isolated `-env:UserInstallation`, strict timeout + kill, output check, `--infilter=writer_pdf_import`, metric font check), native Markdown → PDF via **Typst**, Dual Offline OCR (**Tesseract** `ind+eng` vs **RapidOCR** via `ort`), and optional MIT `pdfplumber`/`docling` table extractor.
- **Automation & Desktop Ergonomics**
  - **Watch Folder** (`notify` + file-stability debounce), **Preset Manager** (JSON export/import), OS **Open With** file associations, reusable **Before/After Slider**, and live **Space Savings Calculator (MB & %)**.

---

## Architecture Highlights

- **Path-Only IPC**: Frontend sends only disk paths (`string`) to Rust via `invoke()`, never raw file buffers. Progress streams over `tauri::ipc::Channel`.
- **Dual Async Worker Pools**: Adaptive `cpu_pool` (scales with logical CPU cores) + serialized `gpu_ai_pool` (`1` slot) keep the desktop responsive during heavy batches.
- **Zero-DB Persistence**: `tauri-plugin-store` JSON for presets/preferences + browser `IndexedDB` for job history and thumbnail cache.
- **Strict Offline CSP**: External network origins are blocked in the WebView (`src-tauri/tauri.conf.json`). Only the Rust backend downloads explicitly requested AI models with SHA-256 verification.

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+O` | Add files to batch queue |
| `Ctrl+Enter` | Start all queued jobs |
| `Ctrl+,` | Open Settings, Watch Folder, Preset Manager & Licenses |
| `1` – `5` | Switch category (`Fotografi`, `Web`, `Video & Audio`, `Dokumen`, `AI Studio`) |
| `Escape` | Close modal / cancel active jobs |

---

## Development & Build

### Prerequisites
- **Node.js 22+** & **npm**
- **Rust (`rustup` / `cargo`)** + platform native libs (`libvips`, `exiv2` / `rexiv2`)
- Optional external/sidecar tools: FFmpeg LGPL (`src-tauri/binaries/ffmpeg-<target-triple>`), LibreOffice Headless, Typst, Tesseract OCR, QPDF, `pdfcpu`.

### Commands
```bash
npm install
npm run check          # SvelteKit sync + TypeScript/Svelte check
npm run build          # Static frontend production build (build/)
npm run tauri dev      # Launch Tauri v2 desktop app in dev mode
npm run tauri build    # Build production desktop bundle
```

---

## License Compliance

See [THIRD_PARTY_LICENSES.md](./THIRD_PARTY_LICENSES.md) for complete MIT, Apache-2.0, BSD, MPL-2.0, and LGPL dynamic-linking/sidecar attributions.
