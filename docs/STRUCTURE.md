# Repository Structure — Lancea Converter

```text
lancea-converter-app/
├── .agent/
│   └── skills/
│       ├── skill-antislop.md
│       ├── skill-caveman.md
│       ├── skill-gsap.md
│       ├── skill-image-web.md
│       ├── skill-tauri.md
│       ├── skill-tracker-git.md
│       └── skill-ui.md
├── docs/
│   ├── PROGRESS.md
│   └── STRUCTURE.md
├── src/
│   ├── app.css
│   ├── app.html
│   ├── lib/
│   │   ├── components/
│   │   │   ├── DropZone.svelte
│   │   │   ├── QueueItemRow.svelte
│   │   │   ├── SavingsBar.svelte
│   │   │   └── Sidebar.svelte
│   │   ├── features/
│   │   │   ├── ai/index.ts
│   │   │   ├── doc/index.ts
│   │   │   ├── photo/index.ts
│   │   │   ├── video/index.ts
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
├── src-tauri/
│   ├── Cargo.toml
│   ├── build.rs
│   ├── tauri.conf.json
│   ├── capabilities/
│   │   └── default.json
│   └── src/
│       ├── lib.rs
│       ├── main.rs
│       ├── core/
│       │   ├── mod.rs
│       │   ├── commands.rs         # Path-only IPC + thumbnail/srcset/icon commands
│       │   ├── job.rs              # ConverterEngine, JobRequest/Result/Error, CompressionMode
│       │   └── pool.rs             # Adaptive cpu_pool + 1x gpu_ai_pool
│       └── engines/
│           ├── mod.rs              # Engine registry (Vector -> WebImage -> Baseline)
│           ├── image.rs            # libvips, oxipng, imagequant, mozjpeg, guardrail, srcset, icons
│           ├── vector.rs           # vtracer (Raster -> SVG) & resvg (SVG -> HiDPI Raster)
│           └── passthrough.rs      # Streaming disk fallback engine
├── CHANGELOG.md
├── package.json
├── svelte.config.js
├── tsconfig.json
└── vite.config.ts
```
