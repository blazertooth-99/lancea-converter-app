# Skill: Office Converter, Typst Markdown, Dual Offline OCR & Table Extractor

## Rules
1. **Strict License Compliance (Zero GPL/AGPL)**:
   - Strictly FORBIDDEN: `PyMuPDF` (AGPL), `pdf2docx` (GPL), `Pandoc` (GPL).
   - Permitted stack: LibreOffice Headless (MPL-2.0 external/portable binary), Typst (Apache-2.0), Tesseract (Apache-2.0), RapidOCR via `ort` (Apache-2.0/MIT), optional Docling / `pdfplumber` (MIT) sidecar.
2. **LibreOffice Headless Production Safeguards (Mandatory)**:
   - Always pass a unique per-process profile directory: `-env:UserInstallation=file:///...` (normalized forward slashes on Windows) and clean it up after exit.
   - Enforce a strict execution timeout (`tokio::time::timeout`) and explicitly `kill()` the child process if it hangs or if `CancellationToken` fires.
   - Never trust exit code 0 alone — explicitly verify that the expected output file exists on disk and has `len() > 0`.
   - Always pass `--infilter="writer_pdf_import"` when converting `.pdf` -> `.docx`.
   - Check system font availability for metric-compatible fonts (`Carlito`, `Caladea`, `Liberation Sans/Serif/Mono`) and surface a non-blocking warning in the UI if missing.
3. **Native Markdown -> PDF via Typst (Apache-2.0)**:
   - Convert `.md` -> Typst markup -> `.pdf` natively using Typst (`typst` / `typst-pdf`) without invoking Pandoc or Chromium.
4. **Dual Offline OCR**:
   - Provide an explicit engine toggle: **Tesseract** (clean scans, `ind` + `eng` traineddata) vs **RapidOCR (`ort` ONNX Runtime)** (noisy or low-resolution scans).
   - Support Searchable PDF output and text extraction (`.txt` / `.md`).
5. **Optional PDF Table Extractor Sidecar**:
   - Provide a clean plugin/sidecar contract for `pdfplumber` / `docling` (MIT) to extract PDF tables into `.xlsx` or `.csv`, reporting clear installation/availability status if the optional sidecar is not installed.
