# Changelog

All notable changes to **Lancea Converter** will be documented in this file.

## [Unreleased]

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
