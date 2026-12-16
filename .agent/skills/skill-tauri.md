# Skill: Tauri v2 & SvelteKit Architecture

## Rules
1. **Static Frontend Only**: Use `@sveltejs/adapter-static` with `export const ssr = false;` in `src/routes/+layout.ts`. NEVER create `+server.ts` or server-side SvelteKit endpoints.
2. **Path-Only IPC**: NEVER send raw file bytes (`Vec<u8>`, base64, `ArrayBuffer`) across `invoke()` calls. Pass absolute file paths (`string`) only; Rust reads/writes disk directly.
3. **Real-Time Progress via Channel**: Stream job progress, stage updates, and completion events from Rust to frontend using `tauri::ipc::Channel<T>`. Do not poll.
4. **Zero-DB Persistence**:
   - Use `tauri-plugin-store` (JSON file on disk) for app preferences and conversion presets.
   - Use browser `IndexedDB` for job history, savings telemetry, and thumbnail cache.
   - No SQLite or external database servers.
5. **Cancellation & Concurrency**: Support per-job cancellation via `tokio_util::sync::CancellationToken` or atomic flags. Separate CPU-bound (`cpu_pool`) and GPU/AI (`gpu_ai_pool`) workloads.
6. **Capabilities**: Declare minimal Tauri v2 permissions in `src-tauri/capabilities/default.json`.
