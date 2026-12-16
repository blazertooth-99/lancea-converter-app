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

## Registered Crates (Task 1 & Task 2)
- Core: `tauri`, `tauri-plugin-store`, `tauri-plugin-dialog`, `tokio`, `tokio-util`, `async-trait`, `serde`, `serde_json`, `thiserror`, `uuid`
- Web Image & Vector: `libvips` (`libheif`, `libjxl`, `libwebp`), `oxipng`, `imagequant` (pngquant), `png`, `mozjpeg`, `vtracer`, `resvg`, `base64`
