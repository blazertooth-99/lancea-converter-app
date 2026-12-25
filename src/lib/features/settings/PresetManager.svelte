<script lang="ts">
	import { Plus, Trash2, Download, Upload, Check, Pencil, AlertCircle } from 'lucide-svelte';
	import { CATEGORY_MAP } from '$lib/stores/queue.svelte';
	import { exportPresetsJson, parseImportedPresetsJson } from '$lib/storage/preferences';
	import type { CategoryId, CompressionMode, ConversionPreset } from '$lib/types/job';

	interface Props {
		presets: ConversionPreset[];
		onSavePreset: (preset: ConversionPreset) => Promise<void>;
		onDeletePreset: (presetId: string) => Promise<void>;
		onApplyPreset: (presetId: string) => Promise<void>;
		onImportPresets: (presets: ConversionPreset[]) => Promise<number>;
	}

	let { presets, onSavePreset, onDeletePreset, onApplyPreset, onImportPresets }: Props = $props();

	let editingId = $state<string | null>(null);
	let name = $state('');
	let category = $state<CategoryId>('web');
	let targetFormat = $state('webp');
	let modeKind = $state<CompressionMode['mode']>('visuallyLossless');
	let quality = $state(82);
	let targetKb = $state(150);
	let outputSuffix = $state('_lancea');

	let notice = $state<string | null>(null);
	let errorMsg = $state<string | null>(null);
	let fileInputEl: HTMLInputElement | undefined = $state();

	let availableFormats = $derived(CATEGORY_MAP[category].targetFormats);

	function resetForm(): void {
		editingId = null;
		name = '';
		category = 'web';
		targetFormat = 'webp';
		modeKind = 'visuallyLossless';
		quality = 82;
		targetKb = 150;
		outputSuffix = '_lancea';
	}

	function startEdit(preset: ConversionPreset): void {
		editingId = preset.id;
		name = preset.name;
		category = preset.category;
		targetFormat = preset.targetFormat;
		outputSuffix = preset.outputSuffix;
		modeKind = preset.compressionMode.mode;
		if (preset.compressionMode.mode === 'visuallyLossless') {
			quality = preset.compressionMode.quality;
		} else if (preset.compressionMode.mode === 'targetSize') {
			targetKb = Math.max(10, Math.round(preset.compressionMode.targetBytes / 1024));
		}
	}

	async function handleSubmit(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		errorMsg = null;
		notice = null;

		const cleanName = name.trim();
		if (!cleanName) {
			errorMsg = 'Nama preset wajib diisi.';
			return;
		}

		const compressionMode: CompressionMode =
			modeKind === 'lossless'
				? { mode: 'lossless' }
				: modeKind === 'visuallyLossless'
					? { mode: 'visuallyLossless', quality: Math.max(50, Math.min(100, quality)) }
					: { mode: 'targetSize', targetBytes: Math.max(10_240, Math.round(targetKb * 1024)) };

		const id = editingId ?? `${category}-${targetFormat}-${Date.now().toString(36)}`;

		await onSavePreset({
			id,
			name: cleanName,
			category,
			targetFormat,
			compressionMode,
			outputSuffix: outputSuffix.trim() || '_lancea'
		});

		notice = editingId ? `Preset "${cleanName}" diperbarui.` : `Preset "${cleanName}" dibuat.`;
		resetForm();
	}

	function handleExportJson(): void {
		const json = exportPresetsJson(presets);
		const blob = new Blob([json], { type: 'application/json' });
		const url = URL.createObjectURL(blob);
		const a = document.createElement('a');
		a.href = url;
		a.download = 'lancea-presets.json';
		a.click();
		URL.revokeObjectURL(url);
		notice = `${presets.length} preset diekspor ke lancea-presets.json.`;
	}

	async function handleImportFile(event: Event): Promise<void> {
		errorMsg = null;
		notice = null;
		const input = event.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		if (!file) return;

		try {
			const text = await file.text();
			const parsed = parseImportedPresetsJson(text);
			const count = await onImportPresets(parsed);
			notice = `${count} preset berhasil diimpor.`;
		} catch (err) {
			errorMsg = err instanceof Error ? err.message : String(err);
		} finally {
			input.value = '';
		}
	}

	function describeMode(mode: CompressionMode): string {
		if (mode.mode === 'lossless') return 'Lossless';
		if (mode.mode === 'visuallyLossless') return `Visually Lossless Q${mode.quality}`;
		return `Target ${Math.round(mode.targetBytes / 1024)} KB`;
	}
</script>

<div class="space-y-4">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div>
			<h3 class="text-sm font-semibold text-ink">Preset Manager</h3>
			<p class="mt-0.5 text-xs text-ink-muted">
				Simpan, ubah, dan ekspor atau impor konfigurasi konversi lintas kategori.
			</p>
		</div>

		<div class="flex items-center gap-2">
			<input
				bind:this={fileInputEl}
				type="file"
				accept=".json,application/json"
				onchange={handleImportFile}
				class="hidden"
			/>
			<button
				type="button"
				onclick={() => fileInputEl?.click()}
				class="inline-flex items-center gap-1.5 rounded-lg border border-line-strong bg-canvas px-2.5 py-1.5 text-[11px] font-medium text-ink transition-colors hover:bg-surface-subtle"
			>
				<Upload class="h-3.5 w-3.5 text-accent" />
				Impor JSON
			</button>
			<button
				type="button"
				onclick={handleExportJson}
				class="inline-flex items-center gap-1.5 rounded-lg border border-line-strong bg-canvas px-2.5 py-1.5 text-[11px] font-medium text-ink transition-colors hover:bg-surface-subtle"
			>
				<Download class="h-3.5 w-3.5 text-accent" />
				Ekspor JSON
			</button>
		</div>
	</div>

	{#if errorMsg}
		<div class="flex items-center gap-2 rounded-lg bg-danger-soft px-3 py-2 text-[11px] text-danger">
			<AlertCircle class="h-3.5 w-3.5 shrink-0" />
			<span>{errorMsg}</span>
		</div>
	{/if}

	{#if notice}
		<div class="flex items-center gap-2 rounded-lg bg-success-soft px-3 py-2 text-[11px] text-success">
			<Check class="h-3.5 w-3.5 shrink-0" />
			<span>{notice}</span>
		</div>
	{/if}

	<!-- Create / Edit Form -->
	<form
		onsubmit={handleSubmit}
		class="grid gap-3 rounded-xl border border-line bg-canvas p-3.5 text-xs sm:grid-cols-2"
	>
		<label class="space-y-1">
			<span class="text-[11px] font-medium text-ink-secondary">Nama Preset</span>
			<input
				type="text"
				bind:value={name}
				placeholder="Misal: Katalog Produk AVIF"
				class="w-full rounded-md border border-line-strong bg-surface px-2.5 py-1.5 text-xs text-ink placeholder:text-ink-muted focus:border-accent focus:outline-none"
			/>
		</label>

		<div class="grid grid-cols-2 gap-2">
			<label class="space-y-1">
				<span class="text-[11px] font-medium text-ink-secondary">Kategori</span>
				<select
					bind:value={category}
					onchange={() => (targetFormat = CATEGORY_MAP[category].defaultTargetFormat)}
					class="w-full rounded-md border border-line-strong bg-surface px-2.5 py-1.5 text-xs text-ink focus:border-accent focus:outline-none"
				>
					<option value="photo">Fotografi</option>
					<option value="web">Web</option>
					<option value="video">Video & Audio</option>
					<option value="doc">Dokumen</option>
					<option value="ai">AI Studio</option>
				</select>
			</label>

			<label class="space-y-1">
				<span class="text-[11px] font-medium text-ink-secondary">Format</span>
				<select
					bind:value={targetFormat}
					class="w-full rounded-md border border-line-strong bg-surface px-2.5 py-1.5 font-mono text-xs text-ink uppercase focus:border-accent focus:outline-none"
				>
					{#each availableFormats as fmt}
						<option value={fmt}>{fmt.toUpperCase()}</option>
					{/each}
				</select>
			</label>
		</div>

		<div class="grid grid-cols-2 gap-2">
			<label class="space-y-1">
				<span class="text-[11px] font-medium text-ink-secondary">Mode Kompresi</span>
				<select
					bind:value={modeKind}
					class="w-full rounded-md border border-line-strong bg-surface px-2.5 py-1.5 text-xs text-ink focus:border-accent focus:outline-none"
				>
					<option value="lossless">Lossless</option>
					<option value="visuallyLossless">Visually Lossless</option>
					<option value="targetSize">Target Size</option>
				</select>
			</label>

			{#if modeKind === 'visuallyLossless'}
				<label class="space-y-1">
					<span class="text-[11px] font-medium text-ink-secondary">Kualitas (50–100)</span>
					<input
						type="number"
						min="50"
						max="100"
						bind:value={quality}
						class="w-full rounded-md border border-line-strong bg-surface px-2.5 py-1.5 font-mono text-xs text-ink tabular-nums focus:border-accent focus:outline-none"
					/>
				</label>
			{:else if modeKind === 'targetSize'}
				<label class="space-y-1">
					<span class="text-[11px] font-medium text-ink-secondary">Target (KB)</span>
					<input
						type="number"
						min="10"
						step="10"
						bind:value={targetKb}
						class="w-full rounded-md border border-line-strong bg-surface px-2.5 py-1.5 font-mono text-xs text-ink tabular-nums focus:border-accent focus:outline-none"
					/>
				</label>
			{:else}
				<label class="space-y-1">
					<span class="text-[11px] font-medium text-ink-secondary">Suffix File</span>
					<input
						type="text"
						bind:value={outputSuffix}
						class="w-full rounded-md border border-line-strong bg-surface px-2.5 py-1.5 font-mono text-xs text-ink focus:border-accent focus:outline-none"
					/>
				</label>
			{/if}
		</div>

		<div class="flex items-end justify-between gap-2">
			{#if modeKind !== 'lossless'}
				<label class="flex-1 space-y-1">
					<span class="text-[11px] font-medium text-ink-secondary">Suffix Output</span>
					<input
						type="text"
						bind:value={outputSuffix}
						class="w-full rounded-md border border-line-strong bg-surface px-2.5 py-1.5 font-mono text-xs text-ink focus:border-accent focus:outline-none"
					/>
				</label>
			{/if}
			<div class="flex items-center gap-1.5">
				{#if editingId}
					<button
						type="button"
						onclick={resetForm}
						class="rounded-lg border border-line-strong bg-surface px-2.5 py-1.5 text-[11px] text-ink-secondary hover:bg-surface-subtle hover:text-ink"
					>
						Batal
					</button>
				{/if}
				<button
					type="submit"
					class="inline-flex items-center gap-1 rounded-lg bg-accent px-3 py-1.5 text-[11px] font-medium text-accent-ink transition-colors hover:bg-accent-hover"
				>
					<Plus class="h-3.5 w-3.5" />
					{editingId ? 'Simpan' : 'Tambah Preset'}
				</button>
			</div>
		</div>
	</form>

	<!-- Presets List -->
	<div class="max-h-56 space-y-1.5 overflow-y-auto pr-1">
		{#each presets as preset (preset.id)}
			<div
				class="flex items-center justify-between gap-2 rounded-lg border border-line bg-canvas px-3 py-2 text-xs"
			>
				<div class="min-w-0">
					<div class="truncate font-medium text-ink">{preset.name}</div>
					<div class="font-mono text-[10px] text-ink-muted">
						{preset.category} → {preset.targetFormat.toUpperCase()} · {describeMode(
							preset.compressionMode
						)} · {preset.outputSuffix}
					</div>
				</div>

				<div class="flex shrink-0 items-center gap-1.5">
					<button
						type="button"
						onclick={() => void onApplyPreset(preset.id)}
						class="rounded-md border border-accent/30 bg-accent-soft px-2 py-1 text-[10px] font-medium text-accent hover:bg-accent hover:text-accent-ink"
					>
						Pakai
					</button>
					<button
						type="button"
						aria-label="Edit preset {preset.name}"
						onclick={() => startEdit(preset)}
						class="rounded-md border border-line bg-surface p-1 text-ink-muted hover:border-line-strong hover:text-ink"
					>
						<Pencil class="h-3 w-3" />
					</button>
					<button
						type="button"
						disabled={presets.length <= 1}
						aria-label="Hapus preset {preset.name}"
						onclick={() => void onDeletePreset(preset.id)}
						class="rounded-md border border-line bg-surface p-1 text-ink-muted hover:border-danger/40 hover:text-danger disabled:opacity-30"
					>
						<Trash2 class="h-3 w-3" />
					</button>
				</div>
			</div>
		{/each}
	</div>
</div>
