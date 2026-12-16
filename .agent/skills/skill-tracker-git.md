# Skill: Tracker & Git Discipline

## Rules
1. **Docs Sync After Every Task**:
   - Update `docs/PROGRESS.md` with completed task checkboxes and crate/feature inventory.
   - Update `docs/STRUCTURE.md` with newly added Rust & Svelte modules.
   - Append structured entries to `CHANGELOG.md` (Keep a Changelog format).
2. **Self-Review Gate**:
   - Run frontend type-check & build (`npm run check` / `pnpm check`, `npm run build`) and Rust verification (`cargo check`, `cargo clippy`, `cargo test`) whenever toolchains are present.
   - Audit against active domain skills and `skill-antislop.md`.
3. **Atomic Commits**:
   - Commit with Conventional Commits (`feat(scope): ...`) and push to `origin HEAD` once review passes.
