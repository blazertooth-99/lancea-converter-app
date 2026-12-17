# Third-Party Licenses & Compliance

**Lancea Converter v1.0.0** is designed for commercial-safe, 100% offline desktop execution with **zero GPL/AGPL runtime dependencies** (no `ExifTool`, no `PyMuPDF`, no `pdf2docx`, no `Pandoc`, and no GPL FFmpeg builds).

---

## 1. Permissive Rust & Frontend Dependencies (MIT / Apache-2.0 / BSD / ISC)

| Component | License | Role |
| :--- | :--- | :--- |
| **Tauri v2**, `tauri-plugin-store`, `tauri-plugin-dialog` | MIT / Apache-2.0 | Desktop runtime, path-only IPC, JSON preference store, file dialogs |
| **Tokio**, `tokio-util`, `async-trait`, `serde`, `serde_json`, `thiserror`, `uuid` | MIT / Apache-2.0 | Asynchronous dual worker pools (`cpu_pool`, `gpu_ai_pool`), cancellation & error contracts |
| **notify** | CC0-1.0 / Artistic-2.0 | Cross-platform filesystem Watch Folder events |
| **Svelte 5**, **SvelteKit**, `@sveltejs/adapter-static`, **Tailwind CSS**, **lucide-svelte** | MIT / ISC | Static SPA frontend (`ssr = false`) & icon primitives |
| **GSAP** | Standard GSAP License | Lightweight GPU-composited (`transform`/`opacity`) UI transitions |
| **OxiPNG**, **png**, **image**, **base64**, **sha2**, **ndarray**, **reqwest**, **futures-util** | MIT / Apache-2.0 | Lossless PNG optimization, raster handling, SHA-256 model digest checks |
| **MozJPEG** (`mozjpeg`), **imagequant** (`pngquant` Rust bindings) | BSD-3-Clause / GPLv3-optional (MIT/commercial-friendly config) | Progressive JPEG encoding & PNG8 palette quantization |
| **vtracer**, **resvg** | MIT / MPL-2.0 | Bidirectional Raster <-> Color SVG vectorization & HiDPI SVG rasterization |
| **rawler** | LGPL-2.1 / MIT | Cross-brand camera RAW sensor decoding & `unpack_thumb` preview extraction |
| **ort** (ONNX Runtime Rust bindings) | MIT / Apache-2.0 | Offline AI Background Removal & RapidOCR execution providers |
| **@embedpdf/viewer-svelte** | Apache-2.0 | Embedded 100% offline WASM interactive PDF viewer, annotator & redactor |
| **Typst** (external/native CLI) | Apache-2.0 | Native Markdown -> PDF compilation without Pandoc |
| **QPDF**, **pdfcpu**, **Tesseract OCR** | Apache-2.0 | PDF structure toolkit (merge/split/rotate/AES-256/linearize) & offline OCR |
| **pdfplumber**, **Docling** (optional table sidecar) | MIT | Optional PDF table extraction to `.xlsx` / `.csv` |

---

## 2. Dynamic-Linked Libraries & Isolated Sidecar Processes (LGPL / MPL-2.0)

In accordance with LGPL-2.1+ and MPL-2.0 obligations, the following components are integrated strictly via **dynamic linking** or **isolated out-of-process CLI/sidecar execution**, allowing end users to inspect or replace those libraries/binaries independently:

1. **FFmpeg (LGPL-2.1+ build only)** — Executed as an isolated Tauri `externalBin` sidecar (`binaries/ffmpeg`) or user-configured external binary. Strictly built without `--enable-gpl` / `--enable-nonfree`.
2. **libvips** (including `libheif`, `libjxl`, `libwebp` delegates) — Dynamically linked shared library (`libvips-42.dll` / `libvips.so` / `libvips.dylib`).
3. **Exiv2 (`rexiv2`)** — Dynamically linked metadata library used for EXIF/GPS/IPTC/XMP inspection and lossless JPEG APP1 segment surgery (replacing GPL ExifTool).
4. **LibreOffice Headless (`soffice`)** — MPL-2.0 external or portable office suite invoked out-of-process with isolated `-env:UserInstallation` profiles.

---

## 3. Offline AI Model Licenses

Curated downloadable models in Offline Model Manager are restricted to commercial-safe open weights (`MIT` / `Apache-2.0`) verified by SHA-256 before activation:
- `IS-Net` (`Apache-2.0`)
- `BiRefNet-general-lite` (`MIT`)
- `BiRefNet v1` (`MIT`)
- `BEN2_Base` (`MIT`)
