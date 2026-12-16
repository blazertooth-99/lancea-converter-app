# Skill: Offline Interactive PDF Editor & Structure Toolkit

## Rules
1. **Interactive PDF Editing (`@embedpdf/viewer-svelte` WASM, Apache-2.0)**:
   - Embed `@embedpdf/viewer-svelte` inside `src/lib/features/doc/pdf-editor/` with full editing capabilities enabled:
     - Free text (`add text`), highlight, underline, ink/coloring drawing, shapes, stamps, comment/sticky notes, signature (drawn or image), and permanent redaction (rewrite mode).
   - Load local PDFs via Tauri's custom async URI scheme (`lancea-preview://` with `application/pdf` MIME) — never pass raw PDF bytes over `invoke()`.

2. **100% Offline Compliance & Strict CSP (Zero External CDN)**:
   - Bundle local fallback fonts under `static/fonts/` and configure EmbedPDF's `fontFallback` / `wasmUrl` strictly to local `/fonts/` & bundled WASM paths — NEVER point to `cdn.jsdelivr.net`, `unpkg.com`, `fonts.googleapis.com`, or any external host.
   - Enforce a strict offline Content Security Policy in `src-tauri/tauri.conf.json` (`default-src 'self'; font-src 'self' data:; img-src 'self' data: blob: lancea-preview: http://lancea-preview.localhost; connect-src 'self' ipc: http://ipc.localhost lancea-preview: http://lancea-preview.localhost; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self' blob:`) that blocks outbound CDN requests while permitting local WASM execution.

3. **Incremental Save for Digital Signature Preservation**:
   - Default PDF save operations to **incremental save** mode so existing cryptographic/digital signatures remain intact.
   - Only switch to full rewrite mode when **permanent redaction** is explicitly committed so redacted content is physically purged from the PDF object stream.

4. **PDF Structure Toolkit via QPDF / pdfcpu Sidecar (Apache-2.0)**:
   - Resolve `qpdf` and/or `pdfcpu` from Tauri sidecar (`externalBin` target-triple), custom user path, or system `PATH`.
   - Support: **Merge** (multi-file), **Split** (pages / page ranges), **Rotate** (90°/180°/270° on selected pages), **Encrypt / Decrypt AES-256**, and **Linearize** (Fast Web View).
   - Spawn with `kill_on_drop(true)` and reap immediately (`kill()` + `wait()`) on cancellation (zero zombie processes).

5. **2-Layer PDF Compression + Mandatory Size Guardrail**:
   - **Layer 1 (Structural Optimization)**: QPDF object-stream compression (`--object-streams=generate --compress-streams=y --recompress-flate --stream-data=compress`) and linearization.
   - **Layer 2 (Internal Image Downsampling)**: Downsample/recompress embedded images (`pdfcpu optimize` / DPI-targeted recompression) for Visually Lossless or Target Web Size modes.
   - **Mandatory Size Guardrail**: Always compare `output_bytes` vs `input_bytes`. If `output_bytes >= input_bytes`, discard the bloated temp output, preserve original bytes cleanly, and return `already_optimal = true` ("Sudah Optimal").
