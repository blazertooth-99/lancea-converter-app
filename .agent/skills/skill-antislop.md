# Skill: Anti-Slop Engineering

## Rules
1. **No Fake Placeholders or Mock TODOs**: Every wired command, store helper, worker pool, and UI control must execute real logic. No fake `setTimeout` progress bars pretending to convert files, no empty `TODO` stubs in production paths.
2. **No Generic AI Aesthetic**: Strictly forbidden — neon glow, purple/magenta gradients, dark-mode glassmorphism slop, or decorative fluff. Use a disciplined, tactile desktop tool aesthetic (slate/zinc neutrals, subtle surface elevation, single crisp functional accent).
3. **Real Error Handling**: Handle missing files, corrupt/unreadable inputs, permission denied, disk full, and user cancellation with structured `JobError` variants surfaced clearly in the UI.
4. **Deterministic State**: Every batch item transitions cleanly through `queued -> running -> completed | cancelled | failed` with real byte counts and accurate savings math.
