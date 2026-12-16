# Skill: Svelte 5 UI & Desktop Utility Ergonomics

## Rules
1. **Svelte 5 Runes Only**: Use `$state`, `$derived`, `$effect`, `$props`, `$bindable`. Do NOT use legacy Svelte 4 `export let`, `$:`, or `createEventDispatcher`.
2. **Styling**: Use Tailwind CSS utility classes with a clean, neutral desktop utility palette (high-contrast surfaces, crisp 1px borders, tabular numerals `tabular-nums` for file sizes, percentages, and progress).
3. **Desktop Utility Layout**:
   - Fixed compact left sidebar for primary domains (Fotografi, Web, Dokumen) + AI Studio tab.
   - Main workspace with drag-and-drop batch queue, per-file real-time progress bar, cancel button, and live total space-savings readout (MB & %).
   - Responsive across desktop window resizes without horizontal overflow.
4. **Keyboard Shortcuts**: Support desktop shortcuts (`Ctrl+O` add files, `Ctrl+Enter` start queue, `Escape` cancel/clear selection, `1`–`4` switch category tabs) while ignoring keystrokes when an input/textarea is focused.
5. **Accessibility**: Semantic buttons, clear focus rings, `aria-label` on icon-only controls.
