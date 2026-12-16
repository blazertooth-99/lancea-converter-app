# Skill: Lightweight GSAP Motion

## Rules
1. **GPU-Composited Properties Only**: Animate ONLY `transform` (`x`, `y`, `scale`, `rotation`) and `opacity`. Never animate `width`, `height`, `top`, `left`, `margin`, or `padding` (use `scaleX` or CSS transforms for progress indicators where appropriate).
2. **Snappy Desktop Timing**: Keep durations short (`0.14s`–`0.28s`) with crisp easing (`power2.out` / `power3.out`). Motion must never delay user interaction.
3. **Mandatory `gsap.context()` + `$effect` Cleanup**:
   - Always wrap GSAP animations inside `gsap.context(() => { ... }, containerEl)` inside Svelte 5 `$effect`.
   - Always return `() => ctx.revert()` from `$effect` to prevent memory leaks and stale tweens.
4. **Reduced Motion**: Check `window.matchMedia('(prefers-reduced-motion: reduce)').matches` before running animations; if true, skip or set instant state (`gsap.set`).
