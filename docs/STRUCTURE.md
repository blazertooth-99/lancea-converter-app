# Repository Structure — Lancea Converter

```text
lancea-converter-app/
├── .agent/
│   └── skills/
│       ├── skill-ai-onnx.md
│       ├── skill-antislop.md
│       ├── skill-caveman.md
│       ├── skill-ffmpeg-gpu.md
│       ├── skill-gsap.md
│       ├── skill-image-web.md
│       ├── skill-office-ocr.md
│       ├── skill-pdf-offline.md
│       ├── skill-raw-metadata.md
│       ├── skill-release-compliance.md
│       ├── skill-tauri.md
│       ├── skill-tracker-git.md
│       └── skill-ui.md
├── docs/
│   ├── assets/
│   │   ├── preview-workspace.png
│   │   └── preview-ai-studio.png
│   ├── PROGRESS.md
│   └── STRUCTURE.md
├── src/
│   ├── app.css
│   ├── app.html
│   ├── lib/
│   │   ├── components/
│   │   │   ├── BeforeAfterSlider.svelte
│   │   │   ├── DropZone.svelte
│   │   │   ├── QueueItemRow.svelte
│   │   │   ├── SavingsBar.svelte
│   │   │   └── Sidebar.svelte
│   │   ├── features/
│   │   │   ├── ai/
│   │   │   │   ├── index.ts
│   │   │   │   └── AiStudioPanel.svelte
│   │   │   ├── doc/
│   │   │   │   ├── index.ts
│   │   │   │   ├── DocToolsPanel.svelte
│   │   │   │   └── pdf-editor/
│   │   │   │       ├── offline-config.ts
│   │   │   │       ├── OfflinePdfEditor.svelte
│   │   │   │       └── DocPdfPanel.svelte
│   │   │   ├── photo/
│   │   │   │   ├── index.ts
│   │   │   │   └── PhotoToolsPanel.svelte
│   │   │   ├── settings/
│   │   │   │   ├── AboutLicensesPanel.svelte
│   │   │   │   ├── PresetManager.svelte
│   │   │   │   ├── SettingsModal.svelte
│   │   │   │   └── WatchFolderPanel.svelte
│   │   │   ├── video/
│   │   │   │   ├── index.ts
│   │   │   │   └── VideoToolsPanel.svelte
│   │   │   └── web/
│   │   │       ├── index.ts
│   │   │       └── WebToolsPanel.svelte
│   │   ├── ipc/
│   │   │   └── converter.ts
│   │   ├── storage/
│   │   │   ├── indexeddb.ts
│   │   │   └── preferences.ts
│   │   ├── stores/
│   │   │   └── queue.svelte.ts
│   │   └── types/
│   │       └── job.ts
│   └── routes/
│       ├── +layout.svelte
│       ├── +layout.ts              # export const ssr = false
│       └── +page.svelte
├── static/
│   └── fonts/                      # Bundled local OFL/Apache-2.0 fallback & signature fonts (zero CDN)
├── src-tauri/
│   ├── Cargo.toml
│   ├── build.rs
│   ├── tauri.conf.json             # Includes bundle.externalBin ["binaries/ffmpeg"]
│   ├── binaries/
│   │   └── .gitkeep                # Target-triple FFmpeg LGPL sidecars (git-ignored)
│   ├── capabilities/
│   │   └── default.json
│   └── src/
│       ├── lib.rs
│       ├── main.rs
│       ├── core/
│       │   ├── mod.rs
│       │   ├── commands.rs         # Path-only IPC + thumbnail/srcset/icon/metadata/video-hw commands
│       │   ├── job.rs              # ConverterEngine, JobRequest/Result/Error, CompressionMode, VideoProgress
│       │   ├── pool.rs             # Adaptive cpu_pool + 1x gpu_ai_pool
│       │   ├── preview_protocol.rs # Custom async URI protocol (lancea-preview://)
│       │   └── watcher.rs          # Watch Folder (notify + stability debounce + loop guard)
│       └── engines/
│           ├── mod.rs              # Engine registry (AI -> PDF -> Video -> RAW -> Vector -> WebImage -> OfficeDoc -> Baseline)
│           ├── ai/
│           │   ├── mod.rs          # AiStudioEngine (gpu_ai_pool concurrency 1)
│           │   ├── models.rs       # Offline ONNX model manager (MIT/Apache-2.0 + SHA-256)
│           │   ├── runtime.rs      # ort EP priority (DirectML/CUDA/CoreML/OpenVINO/MIGraphX/CPU)
│           │   ├── bg_remove.rs    # Background removal + RAW/HEIC pre-decode
│           │   ├── canvas.rs       # Smart Canvas (solid/passport/gradient/image, auto-trim, padding, radius)
│           │   └── upscaler.rs     # Optional realesrgan-ncnn-vulkan 2x/4x with VRAM-safe tiling
│           ├── doc.rs              # LibreOffice Headless (isolated profile + timeout), Typst MD->PDF, Table sidecar
│           ├── image.rs            # libvips, oxipng, imagequant, mozjpeg, guardrail, srcset, icons
│           ├── metadata.rs         # Exiv2 inspector & lossless JPEG APP1 privacy surgery
│           ├── ocr.rs              # Dual Offline OCR (Tesseract ind+eng & RapidOCR via ort)
│           ├── pdf.rs              # QPDF/pdfcpu toolkit (merge/split/rotate/AES/linearize) & 2-layer compression
│           ├── raw.rs              # rawler cross-brand RAW decoder, WB/ICC, 16-bit TIFF, unpack_thumb
│           ├── vector.rs           # vtracer (Raster -> SVG) & resvg (SVG -> HiDPI Raster)
│           ├── video.rs            # FFmpeg sidecar, GPU HWAccel fallback, 3-mode compression, stderr parser
│           └── passthrough.rs      # Streaming disk fallback engine
├── CHANGELOG.md
├── README.md
├── THIRD_PARTY_LICENSES.md
├── package.json
├── svelte.config.js
├── tsconfig.json
└── vite.config.ts
```
