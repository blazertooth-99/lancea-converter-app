# Skill: Release, Offline CSP Audit & License Compliance

## Rules
1. **Strict 100% Offline Runtime CSP**:
   - Lock `app.security.csp` in `src-tauri/tauri.conf.json` to block all external network origins (`default-src 'self'`, `connect-src 'self' ipc: http://ipc.localhost lancea-preview: http://lancea-preview.localhost`, `img-src 'self' data: blob: asset: https://asset.localhost lancea-preview: http://lancea-preview.localhost`, `font-src 'self' data:`, `worker-src 'self' blob:`).
   - External HTTPS model downloads happen ONLY in the Rust backend (`reqwest`) when the user explicitly clicks download in Offline Model Manager — never from the WebView.
2. **Commercial-Safe License Compliance**:
   - Strictly zero GPL/AGPL runtime dependencies (`PyMuPDF`, `pdf2docx`, `Pandoc`, `ExifTool`, GPL FFmpeg builds).
   - Document all MIT, Apache-2.0, BSD, and dynamically-linked/sidecar LGPL/MPL components (`FFmpeg LGPL`, `libvips`, `libheif`, `LibRaw`/`rawler`, `LibreOffice`) in `THIRD_PARTY_LICENSES.md` and in the UI "Tentang & Lisensi" view.
3. **Target-Triple Sidecar Bundling Checklist**:
   - Place sidecar binaries under `src-tauri/binaries/` with exact Rust target-triple suffixes (`-x86_64-pc-windows-msvc.exe`, `-aarch64-apple-darwin`, `-x86_64-unknown-linux-gnu`), excluded from git tracking.
   - Ensure clean shutdown (`RunEvent::ExitRequested` / `RunEvent::Exit`) cancels all active jobs, stops all Watch Folder watchers, and reaps child processes so zero zombie processes survive app exit.
4. **Watch Folder Safety**:
   - Use `notify` with file-stability debouncing (verify size stability over debounce window before dispatching) and loop-prevention (ignore generated `_lancea` / output suffixes and `.lancea.part` temp files).
