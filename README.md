<div align="center">

# Lancea Converter

**Offline Desktop Converter Personal Assist (`v1.0.0`)**

Fast, local-first batch media, RAW photography, GPU video, offline AI studio, interactive PDF editor, and office/OCR converter built with **Tauri v2**, **Rust (Tokio)**, and **SvelteKit (Svelte 5)**.

Zero cloud uploads. Zero database servers. Strictly offline runtime CSP.

[![Release](https://img.shields.io/badge/Version-v1.0.0-10B981)](CHANGELOG.md)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8DB?logo=tauri&logoColor=white)](https://v2.tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-2021-DEA584?logo=rust&logoColor=black)](https://www.rust-lang.org/)
[![SvelteKit](https://img.shields.io/badge/Svelte-5%20Runes-FF3E00?logo=svelte&logoColor=white)](https://svelte.dev/)
[![Tailwind CSS](https://img.shields.io/badge/Tailwind-v4-06B6D4?logo=tailwindcss&logoColor=white)](https://tailwindcss.com/)
[![ONNX Runtime](https://img.shields.io/badge/ONNX-Offline%20AI-005CED?logo=onnx&logoColor=white)](https://onnxruntime.ai/)
[![Offline First](https://img.shields.io/badge/Privacy-100%25%20Local%20%26%20Offline-10B981)](#architecture--data-flow)

</div>

---

## Preview

### Quiet Studio Workspace — Warm Linen Light (Default)
Minimalist batch workspace with progressive disclosure category options, slim navigation with GSAP active rail, and warm terracotta/sage accents.
![Lancea Converter Desktop Workspace — Warm Linen Light](docs/assets/preview-workspace.png)

### Offline AI Studio — Warm Espresso Dark
1-click Warm Espresso Dark mode with flattened hairline panels, segmented AI task switcher, offline ONNX model manager, and Smart Canvas controls.
![Lancea Converter AI Studio — Warm Espresso Dark](docs/assets/preview-ai-studio.png)

---

## Why Lancea Converter?

Most online converters throttle file sizes, upload private photos and documents to third-party servers, degrade quality unpredictably, or rely on heavy Electron runtimes. **Lancea Converter** runs everything natively on your machine with:

- **Path-Only IPC**: Raw file bytes never cross the JS–Rust IPC boundary; Rust reads and writes directly on disk.
- **Real-Time Streaming Telemetry**: Progress, FPS, ETA, and live space savings stream over `tauri::ipc::Channel` — zero polling.
- **Dual Isolated Worker Pools**: Adaptive `cpu_pool` for parallel batch jobs and serialized `gpu_ai_pool` (concurrency `1`) so heavy GPU/AI workloads never cause VRAM OOM or starve the UI.
- **Mandatory Size Guardrail**: Optimization jobs compare output vs. original bytes. If the output is larger or equal, the original file is preserved cleanly and flagged as **"Sudah Optimal"** (`alreadyOptimal: true`).
- **Zero-DB Local Persistence**: Preferences and presets live in `tauri-plugin-store` (JSON); job history and shrink-on-load thumbnails live in browser `IndexedDB`.
- **Strict Offline CSP**: External network origins are blocked inside the WebView (`src-tauri/tauri.conf.json`). Only the Rust backend downloads explicitly requested AI models with mandatory SHA-256 verification.

---

## Core Features

### 1. Photography RAW Engine & Metadata Privacy
- **Cross-Brand RAW Decoding (`rawler`)**: `.arw`, `.cr2`, `.cr3`, `.nef`, `.raf`, `.dng`, `.orf`, `.rw2`, `.pef`, `.iiq` -> `.jpg`, `.png`, `.tiff` (8/16-bit), `.webp`, `.avif`, `.jxl`, `.heic`.
- **Color Calibration**: White Balance (`AsShot`, `Auto`, `Daylight`) and ICC color profiles (`sRGB`, `Display P3`, `AdobeRGB`).
- **Instant RAW Gallery Preview**: Extracts embedded thumbnails (`unpack_thumb`) via custom async protocol `lancea-preview://` without full demosaicing.
- **Exiv2 Metadata Privacy (`rexiv2`, zero GPL ExifTool)**: Inspects EXIF/GPS/IPTC/XMP and performs bit-perfect lossless JPEG APP1/APP13/COM segment surgery with tag whitelisting (`-Copyright`, `-CreateDate`).
- **Before / After Slider**: Reusable GSAP-animated comparison slider for Photography, Web, and AI outputs.

### 2. Web Image & Bidirectional Vector Engine
- **Modern Formats**: Inputs `.png`, `.jpg`, `.heic`, `.heif`, `.bmp`, `.tiff`, `.gif`, `.webp`, `.jxl`, `.svg` -> Outputs `.webp` (lossy/lossless), `.avif`, `.jxl` (including reversible JPEG archival), `.jpg` (MozJPEG progressive), `.png` (OxiPNG / PNG8 `imagequant`), `.tiff`, `.heic`.
- **3 Compression Modes**:
  - **Lossless**: `oxipng`, lossless MozJPEG Huffman/metadata strip, reversible JPG -> JXL.
  - **Visually Lossless (Default)**: Perceptual quality sweet spot (`Q82–Q86`).
  - **Target Web Size**: Binary search quality (`10..=95`, max 7 iterations) + PNG8 quantization to hit target KB.
- **Responsive Web Packs**: Multi-width `srcset` generator (`480w`, `768w`, `1280w`, `1920w` in AVIF/WebP) with copy-ready `<picture>` HTML, plus multi-size Web Icon Pack generator.
- **Raster <-> Vector**: Color vectorization via `vtracer` and HiDPI SVG rasterization (`1x–4x`) via `resvg`.

### 3. Video & Audio Engine with GPU HWAccel Auto-Fallback
- **Startup Hardware Probing**: Automatically probes and selects the highest-priority hardware encoder in strict fallback order:
  ```text
  NVENC (CUDA) -> Intel QSV -> AMD AMF -> Apple VideoToolbox -> Linux VAAPI -> CPU Software
  ```
- **Complete Format Coverage**:
  - Video Inputs: `.mp4`, `.mkv`, `.mov` (including ProRes), `.avi`, `.mts`, `.m2ts`, `.webm`, `.flv`.
  - Video & Animation Outputs: `.mp4` (H.264/HEVC/AV1), `.mkv`, `.mov`, `.webm` (VP9/AV1), `.gif`, animated `.webp`.
  - Audio Extraction: `.mp3`, `.aac`, `.wav`, `.flac`, `.opus`.
  - Frame / Thumbnail Extraction: `.jpg`, `.webp` at any timestamp.
- **3 Video Compression Modes**:
  - **Remux / Stream Copy (`-c:v copy`)**: Re-wrap containers, strip metadata (`-map_metadata -1`), and optionally compress audio without re-encoding video.
  - **Visually Lossless (Default)**: H.264 CRF 17–18 / HEVC equivalent, mandatory `-hwaccel_output_format` whenever GPU filters are active, strictly forbids CRF 0, and auto-routes 10-bit H.264 to **HEVC Main 10**.
  - **Target Web Size**: Automated two-pass bitrate encoding calculated from probed duration and target MB.
- **Real-Time Progress & Zero-Zombie Cancellation**: Parses FFmpeg `stderr` live for `%`, `fps`, and `ETA`, and reaps child processes immediately (`kill()` + `wait()` + `kill_on_drop(true)`) on cancel.

### 4. Offline AI Studio (ONNX Runtime + Real-ESRGAN)
- **Offline Model Manager**: One-time streaming download with mandatory **SHA-256 verification** before committing to local storage; runs 100% offline afterward.
- **Commercial-Safe Models Only (`MIT` / `Apache-2.0`)**:
  - **Fast Mode (CPU-Friendly)**: `IS-Net` (`Apache-2.0`), `BiRefNet-general-lite` (`MIT`).
  - **Studio Mode (High-Accuracy GPU)**: `BiRefNet v1` (`MIT`), `BEN2_Base` (`MIT`).
- **OS-Native ONNX Execution Providers (`ORT_STRATEGY=system`)**:
  - Windows: `DirectML -> CUDA -> CPU`
  - macOS: `CoreML (MLProgram) -> CPU`
  - Linux: `CUDA -> OpenVINO -> MIGraphX -> CPU`
- **Smart Canvas Post-Cutout**: Transparent RGBA export (`.png`/`.webp`), solid fill, passport red (`#DB1514`) / blue (`#0B4EA2`), linear gradients, custom background images, auto-trim transparent margins, uniform padding, and anti-aliased corner radius.
- **AI Upscaler & Restoration (`realesrgan-ncnn-vulkan`)**: Optional sidecar for 2x / 4x upscaling with mandatory VRAM-safe tiling (`-t 64..=512`, default `256`).

### 5. Offline Interactive PDF Editor, Office, Typst & Dual Offline OCR
- **Interactive WASM PDF Editor (`@embedpdf/viewer-svelte`, Apache-2.0)**: Free text, highlight, underline, ink/coloring drawing, shapes, stamps, comments/sticky notes, drawn/typed/image signatures, and permanent redaction (rewrite mode). Bundled local fonts in `static/fonts/` (zero CDN) + `signedDocumentPolicy: 'protect'` (incremental save).
- **PDF Structure Toolkit & 2-Layer Compression (QPDF / `pdfcpu`, Apache-2.0)**: Merge, Split (page ranges), Rotate (`90°`/`180°`/`270°`), Encrypt/Decrypt AES-256, Linearize (Fast Web View), and 2-Layer Compression with mandatory size guardrail.
- **Office Converter (LibreOffice Headless, MPL-2.0)**: Word/Markup (`.docx`, `.doc`, `.odt`, `.rtf`, `.txt`, `.html`, `.pdf` <-> `.pdf`, `.docx`, `.odt`, `.rtf`, `.txt`, `.html`, `.epub`), Spreadsheets (`.xlsx`, `.xls`, `.ods`, `.csv`, `.tsv`), and Presentations (`.pptx`, `.ppt`, `.odp` -> `.pdf` & slide images) with isolated `-env:UserInstallation`, strict timeout/kill, `--infilter=writer_pdf_import`, and metric-compatible font checks (`Carlito`, `Caladea`, `Liberation`).
- **Native Markdown -> PDF (`Typst`, Apache-2.0)**: Fast, clean native PDF typesetting without Pandoc.
- **Dual Offline OCR & Table Extraction**: **Tesseract** (`ind+eng` for clean scans) + **RapidOCR** via `ort` (noisy/low-res scans) for Searchable PDF, `.txt`, and `.md`, plus optional MIT `pdfplumber`/`docling` PDF table extraction to `.xlsx`/`.csv`.

### 6. Automation & Desktop Ergonomics
- **Quiet Studio Warm Dual-Theme UI**: Default **Warm Linen Light** palette with a 1-click **Warm Espresso Dark** toggle persisted across sessions and synced to the Offline PDF Editor, calibrated to WCAG AA contrast (≥ 4.5:1) with progressive disclosure option panels and GPU-composited GSAP micro-motion (`prefers-reduced-motion` aware).
- **Watch Folder (`notify` v7)**: Monitors chosen folders with file-stability debouncing (`wait_until_file_stable`), loop prevention (`.lancea.part` & output suffixes), and automatic batch dispatch.
- **Preset Manager**: Create, edit, delete, apply, export JSON, and import JSON presets across all 5 categories.
- **OS "Open With" Integration**: Native file associations (`bundle.fileAssociations`) enqueue files directly into the workspace on launch.
- **Live Space-Savings Calculator**: Tracks real input/output byte counts, total MB saved, and compression percentage.

---

## Architecture & Data Flow

```mermaid
flowchart LR
    UI["SvelteKit 5 Desktop UI\n(Batch Queue, Tools Panels, EmbedPDF, Settings)"]
    WATCH["Watch Folder & OS Open With\n(notify v7 + File Stability Debounce)"]
    IPC["Tauri v2 Path-Only IPC\n(invoke + tauri::ipc::Channel)"]
    PROTO["Async URI Protocol\nlancea-preview://"]
    JM["Rust JobManager\n(CancellationToken Registry)"]
    CPU["cpu_pool\n(Adaptive Cores)"]
    GPU["gpu_ai_pool\n(Concurrency = 1)"]

    subgraph Engines["Domain Conversion Engines"]
        E1["RawPhotoEngine & Exiv2"]
        E2["WebImage & Vector Engine"]
        E3["VideoAudioEngine\n(FFmpeg HWAccel)"]
        E4["AiStudioEngine\n(ORT + Real-ESRGAN)"]
        E5["PdfDocumentEngine\n(QPDF + pdfcpu)"]
        E6["Office, Typst & Dual OCR\n(LibreOffice + Typst + Tesseract/RapidOCR)"]
    end

    DISK[("Local Disk\nZero-Cloud I/O")]
    STORE[("Zero-DB Storage\ntauri-plugin-store + IndexedDB")]

    WATCH -- "Stable File Events" --> UI
    UI -- "Absolute Paths + Options" --> IPC
    IPC --> JM
    JM --> CPU
    JM --> GPU
    CPU --> E1 & E2 & E5 & E6
    GPU --> E3 & E4
    E1 & E2 & E3 & E4 & E5 & E6 <--> DISK
    Engines -- "Live Progress / FPS / ETA / Result" --> IPC
    IPC -- "Real-Time Channel Events" --> UI
    DISK -- "Zero-IPC Stream\n(Images / RAW Thumbs / PDF)" --> PROTO --> UI
    UI <--> STORE
```

---

## How It Works

1. **Enqueue & Probe**: Drop files, press `Ctrl+O`, use OS **Open With**, or drop files into an active **Watch Folder**. Rust probes file readability and real byte sizes on disk without loading full payloads into memory.
2. **Route & Schedule**: `JobManager` resolves the matching domain engine, registers a per-job `CancellationToken`, and dispatches the job to `cpu_pool` or `gpu_ai_pool`.
3. **Execute & Stream**: The engine runs natively (Rust crates, ONNX Runtime, or managed sidecar processes), streaming live percentage, stage labels, FPS, and ETA over `tauri::ipc::Channel`.
4. **Guardrail & Finalize**: Optimization engines compare output size against input size, preserving originals whenever a file is already optimal, updating the live total space-savings bar, and recording history in `IndexedDB`.
5. **Inspect & Edit**: Open the GSAP **Before/After Slider** to compare results pixel-by-pixel, or launch the **Offline Interactive PDF Editor** — all streamed directly from disk via `lancea-preview://`.

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl + O` | Add files to the active category queue |
| `Ctrl + Enter` | Start all queued batch jobs |
| `Ctrl + ,` | Open Settings (Watch Folder, Preset Manager, About & Licenses) |
| `1` – `5` | Switch category (`1` Photo · `2` Web · `3` Video & Audio · `4` Documents · `5` AI Studio) |
| `Escape` | Close active modal (PDF Editor / Before-After / Settings) or cancel active jobs |

---

## Tech Stack

| Layer | Technologies |
| :--- | :--- |
| **Desktop Shell** | Tauri v2, Rust (2021), Tokio, `tokio-util`, `notify` v7, `tauri-plugin-store`, `tauri-plugin-dialog` |
| **Frontend** | SvelteKit (`@sveltejs/adapter-static`, `ssr = false`), Svelte 5 Runes, TypeScript, Tailwind CSS v4, GSAP, Lucide |
| **Image & RAW** | `libvips`, `oxipng`, `imagequant`, `mozjpeg`, `vtracer`, `resvg`, `rawler`, `rexiv2` (Exiv2) |
| **Video & Audio** | FFmpeg LGPL sidecar (`externalBin`) / user-provided binary with NVENC/QSV/AMF/VideoToolbox/VAAPI fallback |
| **Offline AI** | `ort` (`ORT_STRATEGY=system`, DirectML/CUDA/CoreML/OpenVINO/MIGraphX/CPU), `ndarray`, `sha2`, `realesrgan-ncnn-vulkan` |
| **PDF, Office & OCR** | `@embedpdf/viewer-svelte` (WASM), local `static/fonts/`, `qpdf`, `pdfcpu`, LibreOffice Headless, Typst, Tesseract, RapidOCR |

---

## Getting Started

### Prerequisites
- **Node.js 22+** & **npm**
- **Rust toolchain** (`rustup`, `cargo`, `rustc`) + Tauri v2 OS native libraries (`libvips`, `exiv2` / `rexiv2`)
- **Optional Sidecar / External Tools** (place target-triple binaries in `src-tauri/binaries/` or make them available on system `PATH`):
  - `ffmpeg-<target-triple>[.exe]` (LGPL build recommended; raw binaries are git-ignored)
  - `qpdf` & `pdfcpu` (Apache-2.0) for PDF structure toolkit & 2-layer compression
  - `realesrgan-ncnn-vulkan` for optional 2x/4x AI upscaling
  - LibreOffice Headless (`soffice`), Typst, Tesseract OCR (`ind+eng`), optional MIT `pdfplumber`/`docling`

### Install & Run

```bash
# 1. Clone repository
git clone https://github.com/blazertooth-99/lancea-converter-app.git
cd lancea-converter-app

# 2. Install frontend dependencies
npm install

# 3. Run in desktop development mode (Tauri + Vite)
npm run tauri dev
```

### Verification & Production Build

```bash
# Frontend type-check & static production bundle
npm run check
npm run build

# Rust checks, lints, and unit tests
cd src-tauri
cargo check
cargo clippy
cargo test

# Build native desktop installer
cd ..
npm run tauri build
```

---

## Documentation & Licensing

- [docs/PROGRESS.md](docs/PROGRESS.md) — Milestone checklist (Tasks 1–8) and registered crate/package inventory
- [docs/STRUCTURE.md](docs/STRUCTURE.md) — Full repository tree and module map
- [CHANGELOG.md](CHANGELOG.md) — Detailed changelog following Keep a Changelog format
- [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) — Commercial-safe MIT, Apache-2.0, BSD, MPL-2.0, and LGPL compliance details (zero GPL/AGPL static bundling)

---

## Contributors

<table>
  <tr>
    <td align="center">
      <b>Lancea</b><br />
      <sub>Developer</sub>
    </td>
    <td align="center">
      <b>Agy</b><br />
      <sub>AI Agent &lt;3</sub>
    </td>
  </tr>
</table>

---

<div align="center">
  <sub>Built with care by <b>Lancea</b> &amp; <b>Agy &lt;3</b> — 100% local, fast, and privacy-first.</sub>
</div>
