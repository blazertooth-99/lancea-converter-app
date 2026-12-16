# Skill: Web Image & Vector Engine

## Rules
1. **Persistent libvips + Shrink-on-Load**:
   - Initialize `libvips` once per process (persistent `VipsApp` via `OnceLock`); never init/shutdown per job.
   - Always generate thumbnails via `libvips::ops::thumbnail` (shrink-on-load) to avoid decoding full-resolution bitmaps into RAM.
2. **3 Transparent Compression Modes**:
   - **Lossless**: `oxipng` for PNG, lossless Huffman/metadata strip without lossy re-encode for JPEG, reversible JPEG -> JXL transcoding option.
   - **Visually Lossless (Default)**: High perceptual quality (`Q82-Q86`) targeting zero visible degradation.
   - **Target Web Size**: Binary search over encoder quality (`10..=95`, max 7 iterations) to land at or under target KB; use `imagequant` (`pngquant`) palette quantization + `oxipng` for PNG8 target size.
3. **Mandatory Size Guardrail**:
   - After encoding, compare `output_bytes` vs `input_bytes` (when format is same or optimization-only).
   - If `output_bytes >= input_bytes`, discard the bloated temp output, preserve/copy original bytes cleanly, and mark `already_optimal = true` so the UI displays **"Sudah Optimal"**.
4. **Modern Formats & Vector Fidelity**:
   - Support input: `.png`, `.jpg`, `.jpeg`, `.heic`, `.heif`, `.bmp`, `.tiff`, `.tif`, `.gif`, `.webp`, `.jxl`.
   - Support output: `.webp` (lossy/lossless), `.avif`, `.jxl`, `.jpg` (MozJPEG progressive), `.png` (OxiPNG / PNG8), `.tiff`, `.heic`.
   - Raster -> Color SVG via `vtracer`; SVG -> high-DPI PNG/WebP/JPG via `resvg`.
5. **Responsive Web Delivery**:
   - Generate multi-width `srcset` packs (`480w`, `768w`, `1280w`, `1920w`) in WebP/AVIF without upscaling beyond source width, plus ready-to-paste `<picture>` HTML snippets and multi-size web icon packs.
