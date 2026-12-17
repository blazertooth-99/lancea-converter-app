<script lang="ts">
	import { FolderSync, Play, Pause, Trash2, FolderOpen, AlertCircle } from 'lucide-svelte';
	import { CATEGORY_MAP } from '$lib/stores/queue.svelte';
	import { pickOutputDirectory } from '$lib/ipc/converter';
	import type { ConversionPreset, WatchRule, WatchRuleStatus } from '$lib/types/job';

	interface Props {
		presets: ConversionPreset[];
		watchRules: WatchRule[];
		activeWatchers: WatchRuleStatus[];
		isDesktop: boolean;
		onUpsertRule: (rule: WatchRule) => Promise<void>;
		onToggleRule: (ruleId: string, enabled: boolean) => Promise<void>;
		onRemoveRule: (ruleId: string) => Promise<void>;
	}

	let {
		presets,
		watchRules,
		activeWatchers,
		isDesktop,
		onUpsertRule,
		onToggleRule,
		onRemoveRule
	}: Props = $props();

	let folderPath = $state('');
	let outputDir = $state('');
	let selectedPresetId = $state('');
	let debounceMs = $state(800);
	let errorMsg = $state<string | null>(null);

	$effect(() => {
		if (!selectedPresetId && presets.length > 0) {
			selectedPresetId = presets[0].id;
		}
	});

	async function pickFolder(target: 'watch' | 'output'): Promise<void> {
		if (!isDesktop) {
			errorMsg = 'Jalankan via `npm run tauri dev` untuk memilih folder lokal.';
			return;
		}
		const dir = await pickOutputDirectory();
		if (!dir) return;
		if (target === 'watch') {
			folderPath = dir;
		} else {
			outputDir = dir;
		}
	}

	async function handleAddRule(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		errorMsg = null;

		if (!isDesktop) {
			errorMsg = 'Watch Folder membutuhkan runtime desktop Tauri (Rust notify).';
			return;
		}
		if (!folderPath.trim()) {
			errorMsg = 'Pilih folder yang akan dipantau.';
			return;
		}

		const preset = presets.find((p) => p.id === selectedPresetId) ?? presets[0];
		if (!preset) {
			errorMsg = 'Belum ada preset yang dipilih.';
			return;
		}

		const rule: WatchRule = {
			id: `watch-${Date.now().toString(36)}`,
			folderPath: folderPath.trim(),
			outputDir: outputDir.trim() || null,
			presetId: preset.id,
			category: preset.category,
			targetFormat: preset.targetFormat,
			compressionMode: structuredClone(preset.compressionMode),
			outputSuffix: preset.outputSuffix || '_lancea',
			extensions: CATEGORY_MAP[preset.category].acceptedExtensions,
			debounceMs: Math.max(300, Math.min(5000, debounceMs)),
			enabled: true
		};

		try {
			await onUpsertRule(rule);
			folderPath = '';
			outputDir = '';
		} catch (err) {
			errorMsg = err instanceof Error ? err.message : String(err);
		}
	}

	function isRuleRunning(ruleId: string): boolean {
		return activeWatchers.some((w) => w.id === ruleId && w.active);
	}
</script>

<div class="space-y-4">
	<div>
		<h3 class="text-xs font-semibold text-zinc-100">Watch Folder Otomatis (notify + Debounce)</h3>
		<p class="text-[11px] text-zinc-500">
			File baru yang masuk ke folder pantauan akan ditunggu hingga selesai disalin (stabil) lalu
			dikonversi otomatis sesuai preset.
		</p>
	</div>

	{#if errorMsg}
		<div
			class="flex items-center gap-2 rounded border border-red-500/30 bg-red-950/30 px-2.5 py-1.5 text-[11px] text-red-300"
		>
			<AlertCircle class="h-3.5 w-3.5 shrink-0" />
			<span>{errorMsg}</span>
		</div>
	{/if}

	<form
		onsubmit={handleAddRule}
		class="space-y-2.5 rounded-md border border-zinc-800 bg-zinc-900/50 p-3 text-xs"
	>
		<div class="grid gap-2 sm:grid-cols-2">
			<div class="space-y-1">
				<span class="text-[11px] text-zinc-400">Folder Pantauan</span>
				<div class="flex gap-1.5">
					<input
						type="text"
						bind:value={folderPath}
						placeholder="D:\Inbox\Exports"
						class="min-w-0 flex-1 rounded border border-zinc-700 bg-zinc-950 px-2 py-1 font-mono text-[11px] text-zinc-100 focus:border-emerald-500 focus:outline-none"
					/>
					<button
						type="button"
						onclick={() => void pickFolder('watch')}
						class="rounded border border-zinc-700 bg-zinc-800 px-2 py-1 text-[11px] text-zinc-200 hover:bg-zinc-700"
					>
						<FolderOpen class="h-3.5 w-3.5" />
					</button>
				</div>
			</div>

			<div class="space-y-1">
				<span class="text-[11px] text-zinc-400">Folder Output (Opsional)</span>
				<div class="flex gap-1.5">
					<input
						type="text"
						bind:value={outputDir}
						placeholder="Kosong = sama dengan input"
						class="min-w-0 flex-1 rounded border border-zinc-700 bg-zinc-950 px-2 py-1 font-mono text-[11px] text-zinc-100 focus:border-emerald-500 focus:outline-none"
					/>
					<button
						type="button"
						onclick={() => void pickFolder('output')}
						class="rounded border border-zinc-700 bg-zinc-800 px-2 py-1 text-[11px] text-zinc-200 hover:bg-zinc-700"
					>
						<FolderOpen class="h-3.5 w-3.5" />
					</button>
				</div>
			</div>
		</div>

		<div class="flex flex-wrap items-end gap-3">
			<label class="min-w-48 flex-1 space-y-1">
				<span class="text-[11px] text-zinc-400">Preset Konversi</span>
				<select
					bind:value={selectedPresetId}
					class="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 text-xs text-zinc-100 focus:border-emerald-500 focus:outline-none"
				>
					{#each presets as preset}
						<option value={preset.id}>{preset.name}</option>
					{/each}
				</select>
			</label>

			<label class="w-32 space-y-1">
				<span class="text-[11px] text-zinc-400">Debounce (ms)</span>
				<input
					type="number"
					min="300"
					max="5000"
					step="100"
					bind:value={debounceMs}
					class="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 font-mono text-xs text-zinc-100 focus:border-emerald-500 focus:outline-none"
				/>
			</label>

			<button
				type="submit"
				class="inline-flex items-center gap-1.5 rounded border border-emerald-500/40 bg-emerald-600 px-3 py-1.5 text-[11px] font-medium text-zinc-950 hover:bg-emerald-500"
			>
				<FolderSync class="h-3.5 w-3.5" />
				Aktifkan Watcher
			</button>
		</div>
	</form>

	<!-- Active & Saved Watch Rules -->
	{#if watchRules.length === 0}
		<div class="rounded border border-dashed border-zinc-800 px-3 py-4 text-center text-[11px] text-zinc-500">
			Belum ada Watch Folder aktif.
		</div>
	{:else}
		<div class="max-h-52 space-y-1.5 overflow-y-auto pr-1">
			{#each watchRules as rule (rule.id)}
				{@const running = isRuleRunning(rule.id)}
				<div
					class="flex items-center justify-between gap-2 rounded border border-zinc-800 bg-zinc-950/70 px-3 py-2 text-xs"
				>
					<div class="min-w-0">
						<div class="flex items-center gap-2">
							<span
								class="h-2 w-2 shrink-0 rounded-full {running ? 'bg-emerald-400' : 'bg-zinc-600'}"
							></span>
							<span class="truncate font-mono text-[11px] text-zinc-100">{rule.folderPath}</span>
						</div>
						<div class="mt-0.5 font-mono text-[10px] text-zinc-500">
							{rule.category} → {rule.targetFormat.toUpperCase()} · debounce {rule.debounceMs}ms
							{#if rule.outputDir}
								· out: {rule.outputDir}
							{/if}
						</div>
					</div>

					<div class="flex shrink-0 items-center gap-1.5">
						<button
							type="button"
							onclick={() => void onToggleRule(rule.id, !rule.enabled)}
							aria-label={rule.enabled ? 'Jeda watcher' : 'Mulai watcher'}
							class="inline-flex items-center gap-1 rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-[10px] text-zinc-200 hover:bg-zinc-800"
						>
							{#if rule.enabled}
								<Pause class="h-3 w-3 text-amber-400" />
								Jeda
							{:else}
								<Play class="h-3 w-3 text-emerald-400" />
								Aktifkan
							{/if}
						</button>
						<button
							type="button"
							aria-label="Hapus watch rule"
							onclick={() => void onRemoveRule(rule.id)}
							class="rounded border border-zinc-800 bg-zinc-900 p-1 text-zinc-400 hover:text-red-400"
						>
							<Trash2 class="h-3 w-3" />
						</button>
					</div>
				</div>
			{/each}
		</div>
	{/if}
</div>
