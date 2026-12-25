# Warm Minimalist UI Redesign ("Quiet Studio") Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Redesign all frontend views of Lancea Converter into the warm, minimalist "Quiet Studio" desktop UI with dual Warm Linen Light (default) and Warm Espresso Dark themes, progressive disclosure for category options, zero AI-slop styling, and GPU-composited GSAP motion.

**Architecture:** Semantic CSS custom properties in `src/app.css` mapped into Tailwind CSS v4 `@theme inline` tokens drive both themes via `[data-theme="light"|"dark"]`, persisted in `AppPreferences` and mirrored to `localStorage` for CSP-safe instant boot. A reusable `CollapsiblePanel` wraps category toolsets with live 1-line summaries and mounted bodies so DropZone and the batch queue stay primary without losing local tool state; a shared `motion.ts` utility enforces `.agent/skills/skill-gsap.md` constraints across 5 targeted animations.

**Tech Stack:** Svelte 5 (Runes only), SvelteKit (static SPA), Tailwind CSS v4, GSAP 3.12, Lucide Svelte, Tauri v2 frontend APIs.

**Spec:** `docs/superpowers/specs/2026-12-25-warm-ui-redesign-design.md`

## Global Constraints

- **Svelte 5 Runes Only:** Strictly `$state`, `$derived`, `$effect`, `$props`, `$bindable` (no `export let`, `$:`, or `createEventDispatcher`).
- **Strict Offline CSP (`src-tauri/tauri.conf.json`):** No inline `<script>` tags in `src/app.html`, no external font CDN links (`font-src 'self' data:`).
- **Zero Rust Changes:** Do not modify any file under `src-tauri/`.
- **Zero New Dependencies:** Do not add packages to `package.json`.
- **GSAP Discipline (`.agent/skills/skill-gsap.md`):** Animate only `transform` (`x`, `y`, `scale`, `scaleX`, `rotation`) and `opacity`; durations `0.14s–0.24s`; easing `power2.out`/`power3.out`; mandatory `gsap.context()` inside `$effect` with `return () => ctx.revert()`; always honor `prefers-reduced-motion: reduce`.
- **Anti-Slop:** No neon glows, purple/magenta gradients, glassmorphism blur slop, pulsing dots/pills, or triple-nested bordered cards; remove technical jargon (`cpu_pool`, `Path-only IPC`, `Streaming via tauri::ipc::Channel`, `lancea-preview://`) from primary UI surfaces.
- **Window Bounds & Accessibility:** Zero horizontal overflow at `900×620`, `tabular-nums` on all numeric readouts, semantic `<button>` elements, focus rings (`focus-visible`), `aria-label` on icon-only controls, WCAG AA contrast (≥ 4.5:1 text, ≥ 3:1 controls).

## Review Focus

1. **Corrupted/unexpected `localStorage` theme value (`lancea_theme_v1`):** If storage contains anything other than `'light'` or `'dark'` (or throws in restricted environments), fall back silently to `'light'` without crashing boot.
2. **Collapsible panel state retention on collapse/expand:** Collapsing a category panel must keep its child component mounted (`hidden`) so in-progress ONNX model downloads, inspected EXIF results, or OCR previews are preserved when reopened.
3. **Keyboard shortcuts vs. editable inputs & modals:** Pressing `1`–`5`, `Escape`, `Ctrl+O`, `Ctrl+Enter`, `Ctrl+,` must continue working identically, never hijacking typing inside `<input>`/`<select>`/`<textarea>`, and `Escape` must close Settings / PDF Editor / Before-After modals in priority order.
4. **Sidebar sliding indicator on resize or reduced motion:** The GSAP active rail must align accurately with the active nav button on initial mount, category change, and `prefers-reduced-motion: reduce` (snapping via `gsap.set` instead of animating).
5. **Minimum window viewport (`900×620`) & theme contrast:** Output control strip, DropZone, collapsible summary bar, queue rows, and modals must wrap cleanly with zero horizontal scrollbars in both Light and Dark themes, and `<PDFViewer>` in `OfflinePdfEditor` must receive the active `theme` preference.

---

### Task 1: Warm Semantic Design System, Theme Persistence & Motion Utilities

**Files:**
- Modify: `src/lib/types/job.ts:491-499`
- Modify: `src/lib/storage/preferences.ts:60-74,207-220`
- Modify: `src/lib/stores/queue.svelte.ts:79-215` (and add theme methods)
- Modify: `src/app.css`
- Modify: `src/app.html`
- Modify: `src/routes/+layout.svelte`
- Create: `src/lib/utils/motion.ts`
- Modify: `src/lib/features/photo/index.ts`, `src/lib/features/web/index.ts`, `src/lib/features/video/index.ts`, `src/lib/features/doc/index.ts`, `src/lib/features/ai/index.ts`

**Interfaces:**
- Produces:
  - `export type ThemeMode = 'light' | 'dark'` and `AppPreferences.theme?: ThemeMode` in `src/lib/types/job.ts`
  - `queueStore.theme: ThemeMode`, `queueStore.setTheme(mode: ThemeMode): Promise<void>`, `queueStore.toggleTheme(): Promise<void>` in `src/lib/stores/queue.svelte.ts`
  - Tailwind v4 semantic utilities from `src/app.css`: `bg-canvas`, `bg-sidebar`, `bg-surface`, `bg-surface-subtle`, `border-line`, `border-line-strong`, `text-ink`, `text-ink-secondary`, `text-ink-muted`, `bg-accent`, `hover:bg-accent-hover`, `bg-accent-soft`, `text-accent`, `text-accent-ink`, `text-success`, `bg-success-soft`, `text-warn`, `bg-warn-soft`, `text-danger`, `bg-danger-soft`
  - `src/lib/utils/motion.ts`:
    - `export function prefersReducedMotion(): boolean`
    - `export function animateEnter(el: HTMLElement, opts?: { y?: number; scale?: number; duration?: number; fromOpacity?: number }): void`
    - `export function animateSlideIndicator(indicatorEl: HTMLElement, targetEl: HTMLElement, immediate?: boolean): void`

- [ ] **Step 1: Add `ThemeMode` contract to `src/lib/types/job.ts` and defaults in `src/lib/storage/preferences.ts`**

Add `export type ThemeMode = 'light' | 'dark';` and optional `theme?: ThemeMode;` on `AppPreferences` in `src/lib/types/job.ts`. In `src/lib/storage/preferences.ts`, set `theme: 'light'` in `DEFAULT_PREFERENCES` and validate `partial.theme === 'dark' || partial.theme === 'light'` in `mergeDefaults` (falling back to `'light'` for any invalid stored value).

- [ ] **Step 2: Wire theme state and persistence into `src/lib/stores/queue.svelte.ts`**

Export `THEME_STORAGE_KEY = 'lancea_theme_v1'` and helper `applyThemeToDocument(mode: ThemeMode): void` (sets `document.documentElement.dataset.theme = mode` and writes `localStorage` inside a `try/catch`). Expose `theme = $derived<ThemeMode>(this.preferences.theme ?? 'light')`, call `applyThemeToDocument(this.theme)` after `loadPreferences()` in `init()`, and implement `setTheme(mode: ThemeMode)` + `toggleTheme()`.

- [ ] **Step 3: Author warm dual-theme semantic tokens in `src/app.css`, update `src/app.html` and `src/routes/+layout.svelte`**

In `src/app.css`:
- Define `:root` (`data-theme="light"`, `color-scheme: light`) and `:root[data-theme='dark']` (`color-scheme: dark`) custom properties using the exact spec hex/rgba palette (with `--ink-muted: #6B6256` in light and `#968B7E` in dark for WCAG AA contrast).
- Map all tokens in `@theme inline` so Tailwind v4 generates semantic utilities.
- Set crisp native offline system font stack (`-apple-system, BlinkMacSystemFont, "Segoe UI", "Inter", system-ui, sans-serif`) and warm subtle scrollbars.
In `src/app.html`: set `<html lang="en" data-theme="light">`, remove `zinc-950`/`emerald-500` classes from `<body>`, use `bg-canvas text-ink antialiased selection:bg-accent-soft selection:text-ink`, with **no inline `<script>`**.
In `src/routes/+layout.svelte`: synchronously read `localStorage.getItem('lancea_theme_v1')` inside a `try/catch` guarded by `typeof document !== 'undefined'`, validate `'light' | 'dark'`, and set `document.documentElement.dataset.theme` before first paint.

- [ ] **Step 4: Create `src/lib/utils/motion.ts` and simplify category `shortDescription` strings**

Create `src/lib/utils/motion.ts` implementing `prefersReducedMotion`, `animateEnter` (`y`/`scale`/`opacity` only, `duration <= 0.22`, `power2.out`, `clearProps: 'transform,opacity'`), and `animateSlideIndicator` (`y` transform relative to offset container, `duration: 0.2`, `power3.out`, or `gsap.set` when `immediate || prefersReducedMotion()`).
Update `shortDescription` in `src/lib/features/{photo,web,video,doc,ai}/index.ts` to plain-language Indonesian copy:
- `photo`: `'Konversi RAW, HEIC, AVIF, profil warna & privasi metadata'`
- `web`: `'Optimasi gambar web, SVG, srcset & paket ikon'`
- `video`: `'Transcode video & audio lokal dengan akselerasi hardware'`
- `doc`: `'Konversi dokumen Office, editor PDF offline, OCR & tabel'`
- `ai`: `'Hapus background & perbesar resolusi gambar secara lokal'`

- [ ] **Step 5: Verify TypeScript & Svelte checks**

Run: `npm run check`
Expected: `svelte-check found 0 errors and 0 warnings` (or 0 errors).

- [ ] **Step 6: Commit Task 1**

```bash
git add src/app.css src/app.html src/routes/+layout.svelte src/lib/types/job.ts src/lib/storage/preferences.ts src/lib/stores/queue.svelte.ts src/lib/utils/motion.ts src/lib/features/*/index.ts
git commit -m "feat(ui): add warm dual-theme semantic tokens, theme persistence, and GSAP motion helper"
```

---

### Task 2: Reusable `CollapsiblePanel` & Core Shell Components

**Files:**
- Create: `src/lib/components/CollapsiblePanel.svelte`
- Modify: `src/lib/components/Sidebar.svelte`
- Modify: `src/lib/components/DropZone.svelte`
- Modify: `src/lib/components/QueueItemRow.svelte`
- Modify: `src/lib/components/SavingsBar.svelte`
- Modify: `src/lib/components/BeforeAfterSlider.svelte`

**Interfaces:**
- Consumes: Task 1 semantic Tailwind utilities (`bg-canvas`, `bg-sidebar`, `bg-surface`, `bg-surface-subtle`, `border-line`, `text-ink`, `bg-accent`, `text-success`, etc.), `ThemeMode`, `src/lib/utils/motion.ts`.
- Produces:
  - `CollapsiblePanel.svelte` props: `{ title: string; summary: string; expanded?: boolean ($bindable); badge?: string; headerAction?: Snippet; children: Snippet }`
  - `Sidebar.svelte` props: `{ activeCategory: CategoryId; poolStats: PoolStats | null; isDesktop: boolean; theme: ThemeMode; activeWatchCount?: number; onSelectCategory: (category: CategoryId) => void; onToggleTheme: () => void; onOpenSettings: () => void }`

- [ ] **Step 1: Create `src/lib/components/CollapsiblePanel.svelte`**

Build a Svelte 5 Runes component with:
- Single `1px border-line bg-surface rounded-xl` container.
- Clickable header button (`aria-expanded={expanded}`) showing rotating `ChevronRight` (GSAP `rotation: expanded ? 90 : 0`, `0.16s`, `power2.out`), `title`, live truncated `summary` in `text-ink-muted`, optional `badge`, and optional `headerAction` snippet rendered cleanly beside the toggle without triggering collapse (separate flex sibling, not nested inside `<button>`).
- Body wrapper kept **mounted** via `class:hidden={!expanded}` with `border-t border-line` so child state (ONNX downloads, EXIF inspection, OCR results) survives collapsing; run `animateEnter(bodyEl, { y: -4, duration: 0.18 })` inside `gsap.context()` in `$effect` whenever `expanded` transitions to `true`.

- [ ] **Step 2: Redesign `src/lib/components/Sidebar.svelte`**

Implement the slim `w-56` (`224px`) warm sidebar (`bg-sidebar border-r border-line`):
- Brand mark (`bg-accent-soft text-accent`) + `Lancea` + `Konverter Lokal`.
- Single-line nav items (`Fotografi`, `Web`, `Video & Audio`, `Dokumen` + hairline divider + `AI Studio`) with icon, label, and right-aligned subtle `<kbd>` (`1`–`5`), removing redundant format sub-hints.
- Add a positioned `2.5px` terracotta rail (`bg-accent rounded-full`) inside the nav container animated via `animateSlideIndicator` on `activeCategory` change (using `gsap.context()` + `immediate: true` on initial mount or reduced motion).
- Replace the heavy `Worker Pools` card and shortcut legend with a compact quiet footer:
  - Row 1: status dot (`bg-success` if desktop else `bg-warn`) + `Siap` / `Preview` + compact `CPU a/b · GPU c/d` (`tabular-nums`).
  - Row 2: `Pengaturan` button (optional watch count pill when `activeWatchCount > 0`) + icon-only theme toggle button (`Sun` when dark, `Moon` when light, `aria-label="Ganti tema tampilan"`).

- [ ] **Step 3: Redesign `src/lib/components/DropZone.svelte`, `QueueItemRow.svelte`, `SavingsBar.svelte`, and `BeforeAfterSlider.svelte`**

- `DropZone.svelte`: Warm `rounded-xl border border-dashed border-line-strong bg-surface/70` (drag-over: `border-accent bg-accent-soft`). Remove `"Path-only IPC — file dibaca langsung..."` copy. Keep crisp empty & compact layouts, single `Pilih File` button (`Ctrl+O`), and GSAP `scale: isDragOver ? 1.006 : 1` (`0.16s`, `gsap.context()` + reduced motion).
- `QueueItemRow.svelte`: Warm `rounded-lg border border-line bg-surface`, thumbnail, calm status icons (`text-accent` running, `text-success` completed, `text-danger` failed), concise `EXT → TARGET` pill, `tabular-nums` bytes + warm sage savings `%`, contextual actions (`Batal`, `Bandingkan`, `Ulangi`, `Hapus`), thin bottom `h-0.5` progress bar using `scaleX` (`bg-accent` running, `bg-success` completed, `bg-danger` failed), warm danger error strip, and GSAP entry via `animateEnter`.
- `SavingsBar.svelte`: Slim single-line footer (`border-t border-line bg-sidebar/70 px-6 py-2.5`), warm sage total saved MB & %, subtle `Asli` / `Hasil` readouts, quiet queue counters (`Proses`/`Gagal` shown only when `> 0`), and `Bersihkan` button.
- `BeforeAfterSlider.svelte`: Warm modal scrim (`bg-[#161311]/55`), warm surface shell, remove `lancea-preview://` badge, terracotta divider handle (`bg-accent`), `0%/50%/100%` buttons, accessible range input, GSAP modal enter via `animateEnter`.

- [ ] **Step 4: Verify TypeScript & Svelte checks**

Run: `npm run check`
Expected: 0 errors in Task 2 components (note: `+page.svelte` will be updated in Task 3 to pass `theme` & `onToggleTheme` to `Sidebar`; either add optional defaults temporarily or proceed directly to Task 3 before commit — keep `theme = 'light'` and `onToggleTheme = () => {}` defaulted in `Sidebar` props so Task 2 compiles cleanly standalone!).

- [ ] **Step 5: Commit Task 2**

```bash
git add src/lib/components/
git commit -m "feat(ui): redesign core shell components and add CollapsiblePanel with GSAP motion"
```

---

### Task 3: Main Workspace Shell (`+page.svelte`) & Progressive Disclosure Wiring

**Files:**
- Modify: `src/routes/+page.svelte`

**Interfaces:**
- Consumes: `queueStore.theme`, `queueStore.toggleTheme()`, `CollapsiblePanel`, redesigned `Sidebar`, `DropZone`, `QueueItemRow`, `SavingsBar`, `BeforeAfterSlider`, `animateEnter` from `src/lib/utils/motion.ts`.
- Produces: Complete Quiet Studio workspace shell passing `theme={queueStore.theme}` to `Sidebar` and `OfflinePdfEditor`.

- [ ] **Step 1: Refactor header, integrated output strip, and `<main>` workspace layout in `src/routes/+page.svelte`**

- Remove `cpu_pool (auto)` / `gpu_ai_pool (1x)` badge and `Streaming via tauri::ipc::Channel` caption.
- Style header with `border-b border-line bg-canvas px-6 py-4`, clean category heading (`text-base font-semibold tracking-tight text-ink`), muted subtitle (`text-xs text-ink-muted`), secondary `Tambah File`, conditional `Batal Semua`, and primary terracotta `Mulai Batch (N)`.
- Integrate output strip cleanly (`rounded-lg border border-line bg-sidebar/60 px-3 py-2`) with warm native selects, terracotta range slider (`accent-[var(--color-accent)]`), `tabular-nums` quality/target inputs, and right-aligned Preset selector.
- Wrap `<main>` content in a comfortable `mx-auto flex w-full max-w-5xl flex-col gap-4` container.
- Keep category transition GSAP animation via `animateEnter(workspaceEl, { y: 6, fromOpacity: 0.55, duration: 0.18 })` inside `gsap.context()`.

- [ ] **Step 2: Wire `CollapsiblePanel` with live 1-line summaries per category and 1-click PDF Editor action**

- Add `let expandedByCategory = $state<Record<CategoryId, boolean>>({ photo: false, web: false, video: false, doc: false, ai: false });`.
- Add derived live summary string `activeOptionsSummary` per category:
  - `photo`: White Balance label + ICC profile + optional `TIFF 16-bit`
  - `web`: active toggles (`JXL Rev`, `WebP Lossless`, `PNG8`) + `SVG ${svgScale}x`
  - `video`: Codec + resolution (`Asli` / `1080p`...) + active HWAccel backend
  - `doc`: `PDF ${imageDpi} DPI` + `Linearize` (if on) + `Editor & OCR`
  - `ai`: task (`Hapus Background` / `Upscaler ${scale}x`) + active model/preset
- On `doc`, wrap both `DocPdfPanel` and `DocToolsPanel` inside a single `CollapsiblePanel` (`Opsi Dokumen & PDF`) separated by a crisp `border-t border-line pt-4`, and pass a `headerAction` snippet with a compact `Buka Editor PDF` button that triggers `pickInputFiles(['pdf'])` and sets `editingPdfPath` directly (or displays the friendly preview notice if `!queueStore.isDesktop`).
- Pass `theme={queueStore.theme}` into `OfflinePdfEditor` (first ensure Task 4 adds `theme?: ThemeMode` prop, or add `theme?: ThemeMode` in `OfflinePdfEditor` right here or default it cleanly — let's update `OfflinePdfEditor` prop signature in Task 3 or Task 4; updating `OfflinePdfEditor.svelte` in Task 4 means Task 3 should either include `OfflinePdfEditor` or wait to pass `theme` until Task 4. Better: keep `OfflinePdfEditor.svelte` prop update in Task 4 and pass `theme={queueStore.theme}` in Task 4, OR include `OfflinePdfEditor.svelte` prop stub in Task 3. Simplest & cleanest: pass `theme={queueStore.theme}` in Task 4 when redesigning `OfflinePdfEditor.svelte`, so Task 3 compiles cleanly with `npm run check`!).
- Preserve every keyboard shortcut (`Ctrl+O`, `Ctrl+Enter`, `Ctrl+,`, `Escape`, `1`–`5`) and Tauri drag-drop / watch-folder listener verbatim.

- [ ] **Step 3: Verify TypeScript & Svelte checks**

Run: `npm run check`
Expected: 0 errors.

- [ ] **Step 4: Commit Task 3**

```bash
git add src/routes/+page.svelte
git commit -m "feat(ui): integrate Quiet Studio workspace header and collapsible category options"
```

---

### Task 4: Redesign & Flatten Category Feature Panels

**Files:**
- Modify: `src/lib/features/photo/PhotoToolsPanel.svelte`
- Modify: `src/lib/features/web/WebToolsPanel.svelte`
- Modify: `src/lib/features/video/VideoToolsPanel.svelte`
- Modify: `src/lib/features/doc/pdf-editor/DocPdfPanel.svelte`
- Modify: `src/lib/features/doc/pdf-editor/OfflinePdfEditor.svelte`
- Modify: `src/lib/features/doc/DocToolsPanel.svelte`
- Modify: `src/lib/features/ai/AiStudioPanel.svelte`
- Modify: `src/routes/+page.svelte` (pass `theme={queueStore.theme}` to `OfflinePdfEditor`)

**Interfaces:**
- Consumes: Task 1 semantic Tailwind utilities & `ThemeMode`.
- Produces: Flattened, warm-themed category panels with zero nested outer card chrome (since `CollapsiblePanel` already provides the outer `bg-surface border-line` shell), plus `OfflinePdfEditor` accepting `theme?: ThemeMode` and passing `theme={{ preference: theme }}` to `<PDFViewer>`.

- [ ] **Step 1: Redesign `PhotoToolsPanel.svelte`, `WebToolsPanel.svelte`, and `VideoToolsPanel.svelte`**

Remove outer card box (`rounded-lg border bg-zinc-900/40 p-3.5`) since `CollapsiblePanel` supplies the container; use flat `space-y-3` sections with `border-t border-line` dividers, warm inputs (`bg-canvas border-line-strong text-ink focus:border-accent`), terracotta checkboxes (`accent-[var(--color-accent)]`), and semantic status badges (`text-success bg-success-soft`, `text-warn bg-warn-soft`, `text-danger bg-danger-soft`).

- [ ] **Step 2: Redesign `DocPdfPanel.svelte`, `DocToolsPanel.svelte`, and `OfflinePdfEditor.svelte`**

- Flatten `DocPdfPanel` and `DocToolsPanel` (replace nested `border-zinc-800 bg-zinc-950/70` boxes with clean hairline sections and `bg-surface-subtle/60` strips).
- Update `OfflinePdfEditor.svelte`: accept `theme?: ThemeMode` (default `'light'`), replace `zinc`/`emerald` chrome with warm tokens, pass `theme={{ preference: theme }}` to `<PDFViewer>`, and wire `theme={queueStore.theme}` in `src/routes/+page.svelte`.

- [ ] **Step 3: Redesign & flatten `AiStudioPanel.svelte`**

Replace the 3-level nested card layout with clean hairline-separated bands inside the panel:
1. Mode segmented control (`Hapus Background` / `AI Upscaler 2x · 4x`) with warm active pill (`bg-accent-soft text-accent border-accent/30`) + subtle `Refresh` button.
2. Preset & Model controls + flattened Offline Model Manager rows (`divide-y divide-line`) with warm terracotta progress bar (`scaleX`) and sage `Terverifikasi` badge.
3. Smart Canvas section (clean horizontal form controls, no heavy nested box).

- [ ] **Step 4: Verify TypeScript & Svelte checks**

Run: `npm run check`
Expected: 0 errors.

- [ ] **Step 5: Commit Task 4**

```bash
git add src/lib/features/photo/ src/lib/features/web/ src/lib/features/video/ src/lib/features/doc/ src/lib/features/ai/ src/routes/+page.svelte
git commit -m "feat(ui): redesign and flatten category feature panels to warm semantic tokens"
```

---

### Task 5: Redesign Settings Modal & Sub-Panels + Full Build & Live Browser Verification

**Files:**
- Modify: `src/lib/features/settings/SettingsModal.svelte`
- Modify: `src/lib/features/settings/WatchFolderPanel.svelte`
- Modify: `src/lib/features/settings/PresetManager.svelte`
- Modify: `src/lib/features/settings/AboutLicensesPanel.svelte`

**Interfaces:**
- Consumes: Task 1 semantic Tailwind utilities & `animateEnter` from `src/lib/utils/motion.ts`.
- Produces: Unified warm Settings modal and zero remaining legacy `zinc-*`/`emerald-*` classes across `src/`.

- [ ] **Step 1: Redesign `SettingsModal.svelte`, `WatchFolderPanel.svelte`, `PresetManager.svelte`, and `AboutLicensesPanel.svelte`**

Migrate all surfaces, tabs, forms, buttons, notices, and license lists to warm semantic tokens (`bg-canvas`, `bg-surface`, `bg-surface-subtle`, `border-line`, `text-ink`, `bg-accent`, `text-success`, `text-warn`, `text-danger`), using `animateEnter` in `SettingsModal.svelte` and flattening inner card borders.

- [ ] **Step 2: Run residual legacy color & jargon audit**

Run: `rg -n "zinc-|emerald-|red-[0-9]|amber-[0-9]|cpu_pool|Path-only IPC|tauri::ipc::Channel|lancea-preview://" src/`
Expected: 0 matches in UI classes/copy (only allowed if `lancea-preview://` appears in IPC URL builder `src/lib/ipc/converter.ts` or license attribution prose in `AboutLicensesPanel.svelte`).

- [ ] **Step 3: Run full type-check and production build**

Run: `npm run check && npm run build`
Expected: Both exit with code `0` and 0 errors.

- [ ] **Step 4: Live browser visual & interaction verification (`vite dev`)**

Start `npm run dev` as a daemon, open `http://localhost:1420` (or Vite port) in the headless browser / Chrome DevTools MCP, and inspect:
1. **Warm Linen Light** default render across all 5 categories (`Fotografi`, `Web`, `Video & Audio`, `Dokumen`, `AI Studio`) — verify contrast, spacing, zero console errors, zero horizontal overflow at `1220×780` and `900×620`.
2. **CollapsiblePanel** expand/collapse on categories, verifying smooth reveal and 1-click `Buka Editor PDF` on Dokumen.
3. **Theme Toggle → Warm Espresso Dark** — verify every surface, sidebar, header, dropzone, collapsible panel, footer, and `SettingsModal` (all 3 tabs) switches cleanly and persists across reload (`localStorage`).
4. **Reduced motion & keyboard shortcuts** — verify `1`–`5`, `Ctrl+,`, `Escape` work cleanly.
Stop the dev server once verified.

- [ ] **Step 5: Commit Task 5**

```bash
git add src/lib/features/settings/
git commit -m "feat(ui): redesign settings modal and sub-panels with warm theme tokens"
```
