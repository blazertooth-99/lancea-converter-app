# Design Specification: Lancea Converter — Warm Minimalist UI Redesign ("Quiet Studio")

**Date:** 2026-12-25  
**Scope:** Frontend UI/UX redesign (`src/` only; zero Rust/Tauri backend changes)  
**Target Aesthetic:** Warm Linen Light (default) + Warm Espresso Dark toggle, minimalist desktop utility, anti-slop, GPU-composited GSAP motion.

---

## 1. Intent & Why

Lancea Converter is an offline desktop batch converter for photography (RAW/HEIC), web assets, video/audio, documents/PDF, and local ONNX AI tools. Today, all 17 frontend views use a cold `zinc-950` dark palette paired with sharp `emerald` accents, expose internal technical jargon (`cpu_pool (auto)`, `Path-only IPC`, `Streaming via tauri::ipc::Channel`, `lancea-preview://`) on primary surfaces, stack nested bordered cards, and keep heavy tool panels permanently expanded—pushing the batch queue below the fold.

This redesign replaces that console-like aesthetic with a calm, warm, tactile desktop studio interface that stays comfortable over long sessions, keeps the primary **drop → configure → convert** flow uncluttered, and preserves 100% of existing offline capabilities and keyboard workflows.

---

## 2. Goals, Non-Goals & Anti-Goals

### Goals
1. **Warm Dual-Theme System:** Default **Warm Linen Light** palette with a 1-click toggle to **Warm Espresso Dark**, persisted in `AppPreferences` and synchronized with `<PDFViewer>` in `OfflinePdfEditor.svelte`.
2. **Minimalist Information Architecture (Quiet Studio):**
   - Slim `224px` sidebar with clean navigation labels and a single-line footer status + theme toggle + settings trigger.
   - Streamlined workspace header with integrated output/compression/preset strip and zero technical jargon on primary surfaces.
   - Collapsible category options (`CollapsiblePanel`) showing a live 1-line summary of active settings when collapsed, keeping `DropZone` and the batch queue as the visual focal point.
   - Flattened feature panels (replace triple-nested bordered cards with hairline dividers and subtle surface shifts).
3. **Disciplined GSAP Motion:** Purposeful, non-blocking animations using GPU-composited properties only (`transform`, `opacity`), snappy `0.14s–0.24s` durations, `gsap.context()` cleanup inside Svelte 5 `$effect`, and strict `prefers-reduced-motion` support.
4. **Full Functional & Accessibility Parity:** Preserve all Tauri IPC commands, file-drop handlers, batch queue deterministic states, error readouts, keyboard shortcuts (`Ctrl+O`, `Ctrl+Enter`, `Ctrl+,`, `Escape`, `1`–`5`), `tabular-nums` alignment, semantic buttons, `aria-label` attributes, and WCAG AA contrast (≥ 4.5:1 text, ≥ 3:1 interactive controls).

### Non-Goals
- No changes to Rust backend (`src-tauri/`), IPC command signatures, or `tauri.conf.json`.
- No new npm dependencies (use existing Svelte 5, Tailwind CSS v4, GSAP 3.12, Lucide Svelte).
- No redesign of business logic, conversion pipelines, or IndexedDB/Tauri store schemas beyond adding an optional `theme` field to `AppPreferences`.

### Anti-Goals (Anti-Slop Guardrails)
- **No** neon glows, purple/magenta gradients, glassmorphism blur cards, pulsing biscuit pills, or decorative gradient headlines.
- **No** fake progress indicators, placeholder stubs, or mocked UI states.
- **No** external font CDN calls (violates strict offline CSP).
- **No** layout-thrashing GSAP animations (`width`, `height`, `top`, `left`, `margin`, `padding`) or slow animations (`> 0.28s`) that delay clicks or typing.

---

## 3. Technical Constraints

1. **Strict Offline CSP (`src-tauri/tauri.conf.json`):**
   - `script-src 'self' 'wasm-unsafe-eval'` — **no inline `<script>` tags** in `src/app.html`.
   - `font-src 'self' data:` — **no external Google Fonts**; use crisp native system UI + monospace stacks.
2. **Svelte 5 Runes Only:** Strictly `$state`, `$derived`, `$effect`, `$props`, `$bindable` (no legacy `export let`, `$:`, or `createEventDispatcher`).
3. **Desktop Window Bounds:** Must remain clean and overflow-free down to `minWidth: 900`, `minHeight: 620`.
4. **Dual Runtime Support:** Works seamlessly in both Tauri desktop (`isDesktop = true`) and browser preview (`npm run dev`, `isDesktop = false`) using `localStorage` fallback for preferences and theme.

---

## 4. Approaches Considered

| Approach | Summary | Trade-off | Status |
| :--- | :--- | :--- | :--- |
| **A. Quiet Studio (Progressive Disclosure)** | Semantic warm Light/Dark tokens, slim `224px` sidebar, decluttered header + output strip, collapsible category option panels with live 1-line summary. | Advanced category options take 1 click to expand, keeping DropZone and queue uncluttered and comfortable even at `900px` width. | **Selected** |
| **B. Warm Split Inspector (3-Column)** | Move output + category options to a collapsible right inspector (`300px`). | Always-visible options, but tight at `900px` minimum window width; requires responsive hiding. | Rejected |
| **C. Pure Surface Reskin** | Swap `zinc`/`emerald` to warm tokens while keeping all vertical panels always open. | Minimal layout diff, but Document and AI Studio tabs remain tall and push batch queue off-screen. | Rejected |

---

## 5. Design Decisions

### 5.1 Warm Semantic Color Tokens (`src/app.css`)

Define semantic CSS custom properties on `:root` (`data-theme="light"`, default) and `:root[data-theme="dark"]`, mapped into Tailwind v4 via `@theme inline` so every component consumes semantic utilities (`bg-canvas`, `bg-surface`, `bg-surface-subtle`, `border-line`, `text-ink`, `text-ink-muted`, `bg-accent`, etc.) with zero hardcoded `zinc-*` or `emerald-*` classes left in `src/`.

| Token | Warm Linen Light (`light`) | Warm Espresso Dark (`dark`) | Usage |
| :--- | :--- | :--- | :--- |
| `--color-canvas` | `#FAF7F2` | `#161311` | Main workspace background |
| `--color-sidebar` | `#F3EDE3` | `#1B1714` | Left sidebar & subtle header chrome |
| `--color-surface` | `#FFFFFF` | `#211D19` | Cards, queue rows, modals, inputs |
| `--color-surface-subtle` | `#EFE8DD` | `#2A241F` | Secondary buttons, hover fills, chips |
| `--color-line` | `#E4DBCE` | `#322C26` | 1px hairline borders & dividers |
| `--color-line-strong` | `#CFC3B2` | `#4A4138` | Hovered/focused borders & dashed dropzone |
| `--color-ink` | `#1F1B17` | `#F1EAE0` | Primary text & headings |
| `--color-ink-secondary` | `#574F46` | `#B9AEA0` | Secondary labels & body copy |
| `--color-ink-muted` | `#7E7467` | `#8A7F72` | Hints, shortcuts, units (≥4.5:1 on canvas/surface in light via `#6E6559` where small text needs extra contrast) |
| `--color-accent` | `#B54D29` | `#D97746` | Primary CTA, active tab accent, slider thumb, focus ring |
| `--color-accent-hover` | `#9C4020` | `#E58859` | Primary CTA hover |
| `--color-accent-soft` | `rgba(181, 77, 41, 0.11)` | `rgba(217, 119, 70, 0.16)` | Active pill tint, drag-over fill |
| `--color-accent-ink` | `#FFFFFF` | `#161311` | Text on solid accent buttons (WCAG AA ≥ 5:1) |
| `--color-success` | `#396E4C` | `#6FA982` | Space saved, completed state, verified badges |
| `--color-success-soft` | `rgba(57, 110, 76, 0.11)` | `rgba(111, 169, 130, 0.15)` | Success notice/badge background |
| `--color-warn` | `#9A5B1A` | `#DBA14E` | Warnings, preview mode pill, larger-output indicator |
| `--color-warn-soft` | `rgba(154, 91, 26, 0.11)` | `rgba(219, 161, 78, 0.15)` | Warning notice background |
| `--color-danger` | `#B43C35` | `#E06D63` | Failed jobs, cancel/delete hover states |
| `--color-danger-soft` | `rgba(180, 60, 53, 0.10)` | `rgba(224, 109, 99, 0.15)` | Error banner background |

**Contrast Note:** `--color-ink-muted` on `#FAF7F2` / `#FFFFFF` will use `#6B6256` (contrast ~5.4:1) so 11px–12px metadata remains effortlessly legible without eye strain; in dark mode `#968B7E` on `#211D19` gives ~4.8:1.

### 5.2 Theme Contract & Persistence

- Extend `src/lib/types/job.ts`:
  - `export type ThemeMode = 'light' | 'dark';`
  - Add `theme?: ThemeMode;` to `AppPreferences`.
- Extend `src/lib/storage/preferences.ts`:
  - Set `theme: 'light'` in `DEFAULT_PREFERENCES` and preserve it in `mergeDefaults`.
- Extend `src/lib/stores/queue.svelte.ts`:
  - Expose `theme = $derived<ThemeMode>(this.preferences.theme ?? 'light')`.
  - Add `setTheme(mode: ThemeMode)` and `toggleTheme()` which apply `document.documentElement.dataset.theme = mode`, mirror to `localStorage.setItem('lancea_theme_v1', mode)` for synchronous first-render read, and persist via `savePreferences`.
- CSP-safe boot (`src/app.html` + `src/routes/+layout.svelte`):
  - `src/app.html` sets `<html lang="en" data-theme="light">` with semantic `bg-canvas text-ink` body classes and **no inline script**.
  - `src/routes/+layout.svelte` reads `localStorage.getItem('lancea_theme_v1')` synchronously in client initialization (guarded by `typeof document !== 'undefined'`) and applies `data-theme` immediately; `queueStore.init()` reconciles with Tauri `plugin-store`.
- `OfflinePdfEditor.svelte` receives `theme: ThemeMode` and passes `theme={{ preference: theme }}` to `<PDFViewer>`.

### 5.3 Layout & Information Hierarchy (Quiet Studio)

1. **Sidebar (`Sidebar.svelte`, fixed `w-56` / `224px`):**
   - **Brand Header:** Minimal warm square mark (`bg-accent-soft text-accent`) + `Lancea` title (`text-sm font-semibold`) + `Konverter Lokal` subtitle.
   - **Primary Nav (`1`–`4`):** `Fotografi`, `Web`, `Video & Audio`, `Dokumen`. Single-line clean items (icon + label + subtle monospace shortcut key `1`–`4`). Drop redundant format sub-hints under each nav item.
   - **AI Studio (`5`):** Separated by a quiet `1px` hairline divider (`AI Studio` + shortcut `5`), styled consistently with the warm palette (no neon green box).
   - **Sliding Active Indicator:** A crisp `2.5px` terracotta rail positioned cleanly on the active nav item, animated vertically via GSAP `y` transform.
   - **Quiet Footer:**
     - Single compact status row: quiet colored dot (`bg-success` in desktop, `bg-warn` in preview) + `Siap` / `Preview` + compact pool readout (`CPU 0/N · GPU 0/1` in `tabular-nums`, tooltip explaining concurrency). Removes the bulky 2-box `Worker Pools` telemetry card and keyboard legend wall.
     - Compact action row: `Pengaturan` button (shows watch-folder count pill only when `activeWatchCount > 0`) + icon-only **Theme Toggle** button (`Sun` / `Moon`, `aria-label="Ganti tema terang/gelap"`, `title`).

2. **Workspace Header (`src/routes/+page.svelte`):**
   - **Title Row:** Category heading (`text-base font-semibold tracking-tight text-ink`) + concise plain-language subtitle (`text-xs text-ink-muted`). Removes `cpu_pool (auto)` / `gpu_ai_pool (1x)` badge.
   - **Primary Actions (Right):**
     - `Tambah File` (subtle secondary button, `+` icon).
     - `Batal Semua` (shown only when `hasActiveJobs`, soft clay-danger styling).
     - `Mulai Batch (N)` (terracotta primary button when `canStartBatch`, muted disabled state when queue is empty).
   - **Integrated Output Strip:** Clean single horizontal bar (`bg-sidebar/70` or `bg-surface` with `border-line`) directly beneath the title row:
     - `Format` select (uppercase mono), divider, `Kompresi` select, inline `Q` range slider + `tabular-nums` value (or `Target KB/MB` input), and right-aligned `Preset` selector.

3. **Main Scrollable Workspace (`<main>`):**
   - Centered max-width reading measure (`max-w-5xl w-full mx-auto`) inside the full-height scrollable pane so ultra-wide monitors stay comfortable and balanced while `900px` windows fill naturally.
   - **Notice Banner:** Shown only when `queueStore.lastNotice` is non-null; clean warm surface with left info icon and `Tutup` button.
   - **DropZone (`DropZone.svelte`):**
     - Empty state: Generous padding (`py-10 px-6`), warm dashed border (`border-line-strong`), calm centered icon tile, clear title (`Seret & lepas file [Kategori] di sini`), subtle format list (`ARW · CR2 · ...`), and a single clean `Pilih File` button with `Ctrl+O` keycap. Removes the technical `"Path-only IPC — file dibaca langsung..."` sentence.
     - Compact state (when `queueStore.items.length > 0`): Single horizontal strip (`py-3 px-4`) keeping drag-and-drop always reachable without stealing vertical space from the queue.
   - **Progressive Disclosure Category Options (`CollapsiblePanel.svelte`):**
     - New reusable Svelte 5 component:
       - Props: `title: string`, `summary: string`, `expanded: boolean` (`$bindable`), `badge?: string`, `children: Snippet`.
       - Collapsed bar: single clean `1px` bordered warm surface row (`px-4 py-2.5`) showing rotating chevron, `Opsi [Kategori]` title, muted live summary string (e.g. `As Shot · sRGB`, `H.264 · Asli · CPU/GPU`, `150 DPI · Editor & OCR`, `Hapus Background · Mode Cepat`), and optional quick status badge.
       - Expanded body: reveals the category panel cleanly separated by a `1px` top hairline, with GSAP GPU-only entrance (`y: -4 -> 0`, `opacity: 0 -> 1`).
     - Expanded state stored per category in `+page.svelte` (`expandedByCategory = $state<Record<CategoryId, boolean>>({ photo: false, web: false, video: false, doc: false, ai: false })`) so switching tabs preserves the user's open/closed preference during the session.
     - **Category-specific decluttering inside each panel:**
       - *Builder call:* Keep `CollapsiblePanel` body mounted (toggled via `hidden` + GSAP `y`/`opacity` reveal on open) so in-progress local state—such as ONNX model downloads, inspected EXIF metadata, or OCR/table results—is never lost when the user collapses the panel.
       - *Builder call:* Simplify overly technical `shortDescription` strings in `src/lib/features/*/index.ts` into plain-language Indonesian descriptions.
       - `PhotoToolsPanel`: Flatten to a clean horizontal controls row (White Balance, ICC, TIFF 16-bit, `Inspeksi & Strip Metadata` button) + clean divider-separated EXIF results when active.
       - `WebToolsPanel`: Flatten toggles + `SVG Scale` + `Paket srcset` / `Paket Ikon Web` actions; clean warm code preview surfaces for generated HTML snippets.
       - `VideoToolsPanel`: Condense HWAccel status + fallback chain into a clean single top row with `Probe GPU`, followed by flat encoding controls and optional frame/custom FFmpeg row.
       - `DocPdfPanel` + `DocToolsPanel`: Unified inside a single `CollapsiblePanel` (`Opsi Dokumen & PDF`) with clean internal hairline dividers instead of two stacked heavy cards; include an optional `headerAction?: Snippet` prop on `CollapsiblePanel` so `Dokumen` exposes a subtle `Buka Editor PDF` button right on the collapsed bar without opening the full panel.
       - `AiStudioPanel`: Flatten the 3-level nested borders into clean hairline-separated sections (Mode segmented toggle `Hapus Background` / `Upscaler 2x·4x`, Model selector & offline manager list, Smart Canvas controls).
   - **Batch Queue (`QueueItemRow.svelte`):**
     - Minimal header: `Antrian · N file` (removes `Streaming via tauri::ipc::Channel`).
     - Row design: Clean `bg-surface` card with `border-line`, optional rounded thumbnail, calm status icon, filename + concise `EXT → TARGET` badge, single-line muted metrics (`input → output`, savings `%` in `--color-success`, stage, live `fps`/`ETA`), right-aligned progress `%` + contextual actions (`Batal`, `Bandingkan`, `Ulangi`, `Hapus`), and thin `3px` bottom progress track animated via `transform: scaleX(...)`.

4. **Bottom Footer (`SavingsBar.svelte`):**
   - Slim single-row bar (`border-t border-line bg-sidebar/60 px-6 py-2.5`):
     - Left: `Total Hemat` readout (`savedMb` + `savedPercent` in warm sage `--color-success`, `tabular-nums`) + subtle `Asli · Hasil` byte summary.
     - Right: Quiet status counters (`Antri`, `Selesai`, plus `Proses` / `Gagal` only when `> 0`) and `Bersihkan` button when finished jobs exist.

5. **Modals (`SettingsModal`, `BeforeAfterSlider`, `OfflinePdfEditor`):**
   - Clean opaque/translucent warm scrim (`bg-[#161311]/45` in light, `bg-black/70` in dark — no heavy glassmorphism blur), crisp `border-line` modal shell (`bg-canvas` / `bg-surface`), warm subtle elevation shadow, consistent close button (`Escape` supported).
   - `BeforeAfterSlider`: Removes `lancea-preview://` protocol badge; uses warm divider accent (`bg-accent`), crisp before/after pills, `0% / 50% / 100%` quick snaps, and accessible range input.
   - `SettingsModal` (`WatchFolderPanel`, `PresetManager`, `AboutLicensesPanel`): Full semantic token migration, flattened inner cards, consistent warm inputs and accent submit buttons.

### 5.4 GSAP Motion System (`src/lib/utils/motion.ts`)

Create a tiny, zero-bloat motion helper adhering strictly to `.agent/skills/skill-gsap.md`:
- `prefersReducedMotion(): boolean` — checks `window.matchMedia('(prefers-reduced-motion: reduce)').matches`.
- `animateEnter(el, opts?)` — `gsap.fromTo` using `y` + `opacity` (optional `scale`), `duration: 0.18–0.22`, `ease: 'power2.out'`, `clearProps: 'transform,opacity'`.
- `animateSlideIndicator(indicatorEl, targetEl)` — moves sidebar active rail via `y` transform (`duration: 0.2`, `ease: 'power3.out'`).
- Every usage wrapped in `gsap.context(() => { ... }, scopeEl)` inside Svelte 5 `$effect` with `return () => ctx.revert()`.
- Target animations (5 total, nothing extraneous):
  1. Sidebar active indicator glide on category change.
  2. Main workspace subtle settle on category switch (`y: 6 -> 0`, `opacity: 0.6 -> 1`, `0.18s`).
  3. `CollapsiblePanel` body reveal (`y: -4 -> 0`, `opacity: 0 -> 1`, `0.18s`) + chevron rotation (`0.16s`).
  4. `DropZone` drag-over micro-scale (`1.006`, `0.16s`) & `QueueItemRow` entry (`y: 6 -> 0`, `opacity: 0 -> 1`, `0.18s`).
  5. Modal entrances (`SettingsModal`, `BeforeAfterSlider`, `OfflinePdfEditor`: `y: 8 -> 0`, `scale: 0.985 -> 1`, `opacity: 0 -> 1`, `0.20s`).

---

## 6. File Impact Map

- **Tokens & Boot:** `src/app.css` (with `color-scheme: light` / `dark` per `[data-theme]`), `src/app.html`, `src/routes/+layout.svelte`
- **State & Contracts:** `src/lib/types/job.ts`, `src/lib/storage/preferences.ts`, `src/lib/stores/queue.svelte.ts`, `src/lib/features/*/index.ts` (clean subtitles)
- **New Reusable UI/Motion Primitives:** `src/lib/utils/motion.ts`, `src/lib/components/CollapsiblePanel.svelte`
- **Core Shell Components:** `src/routes/+page.svelte`, `src/lib/components/Sidebar.svelte`, `src/lib/components/DropZone.svelte`, `src/lib/components/QueueItemRow.svelte`, `src/lib/components/SavingsBar.svelte`, `src/lib/components/BeforeAfterSlider.svelte`
- **Feature Panels:** `src/lib/features/photo/PhotoToolsPanel.svelte`, `src/lib/features/web/WebToolsPanel.svelte`, `src/lib/features/video/VideoToolsPanel.svelte`, `src/lib/features/doc/pdf-editor/DocPdfPanel.svelte`, `src/lib/features/doc/pdf-editor/OfflinePdfEditor.svelte`, `src/lib/features/doc/DocToolsPanel.svelte`, `src/lib/features/ai/AiStudioPanel.svelte`
- **Settings Modal & Sub-Panels:** `src/lib/features/settings/SettingsModal.svelte`, `src/lib/features/settings/WatchFolderPanel.svelte`, `src/lib/features/settings/PresetManager.svelte`, `src/lib/features/settings/AboutLicensesPanel.svelte`

---

## 7. Left to the Builder

- Exact padding/gap fine-tuning within the specified warm visual rhythm during live browser inspection (`vite dev`).
- Custom subtle scrollbar styling in `src/app.css` matching Light/Dark warm tokens, plus migrating all legacy `red-*`/`amber-*` status utilities to `--color-danger`/`--color-warn` semantic tokens.
- Verification checklist: `npm run check` (`svelte-check`), `npm run build`, grep verification confirming zero residual `zinc-*`/`emerald-*` classes across `src/`, and live browser visual inspection of both Warm Light and Warm Dark modes across all 5 categories plus Settings modal.
