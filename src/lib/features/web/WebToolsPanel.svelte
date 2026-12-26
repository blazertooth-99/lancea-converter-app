<script lang="ts">
	import { Copy, Check, Image as ImageIcon, Grid2x2, Code2, AlertCircle } from 'lucide-svelte';
	import {
		generateSrcsetPack,
		generateWebIconPack,
		pickInputFiles,
		pickOutputDirectory
	} from '$lib/ipc/converter';
	import {
		formatBytes,
		formatJobError,
		type IconPackResult,
		type JobError,
		type SrcsetPackResult,
		type WebEngineOptions
	} from '$lib/types/job';

	interface Props {
		options: WebEngineOptions;
		isDesktop: boolean;
		onChangeOptions: (next: WebEngineOptions) => void;
	}

	let { options, isDesktop, onChangeOptions }: Props = $props();

	let srcsetResult = $state<SrcsetPackResult | null>(null);
	let iconPackResult = $state<IconPackResult | null>(null);
	let busyTool = $state<'srcset' | 'icons' | null>(null);
	let toolError = $state<string | null>(null);
	let copiedKind = $state<'picture' | 'icons' | null>(null);
	let altText = $state('Optimized web asset');

	async function runSrcsetPack(): Promise<void> {
		toolError = null;
		if (!isDesktop) {
			toolError = 'Jalankan via `npm run tauri dev` untuk menulis paket srcset ke disk.';
			return;
		}

		const files = await pickInputFiles(['png', 'jpg', 'jpeg', 'webp', 'avif', 'heic', 'tiff', 'jxl']);
		if (files.length === 0) return;

		const outDir = await pickOutputDirectory();
		if (!outDir) return;

		busyTool = 'srcset';
		try {
			srcsetResult = await generateSrcsetPack({
				inputPath: files[0],
				outputDir: outDir,
				widths: [480, 768, 1280, 1920],
				formats: ['avif', 'webp'],
				quality: 82,
				altText
			});
		} catch (err) {
			toolError = formatUnknownError(err);
		} finally {
			busyTool = null;
		}
	}

	async function runIconPack(): Promise<void> {
		toolError = null;
		if (!isDesktop) {
			toolError = 'Jalankan via `npm run tauri dev` untuk menulis paket ikon web ke disk.';
			return;
		}

		const files = await pickInputFiles(['png', 'jpg', 'jpeg', 'webp', 'svg']);
		if (files.length === 0) return;

		const outDir = await pickOutputDirectory();
		if (!outDir) return;

		busyTool = 'icons';
		try {
			iconPackResult = await generateWebIconPack({
				inputPath: files[0],
				outputDir: outDir,
				sizes: [16, 32, 48, 64, 128, 180, 192, 512]
			});
		} catch (err) {
			toolError = formatUnknownError(err);
		} finally {
			busyTool = null;
		}
	}

	async function copySnippet(text: string, kind: 'picture' | 'icons'): Promise<void> {
		try {
			await navigator.clipboard.writeText(text);
			copiedKind = kind;
			setTimeout(() => {
				if (copiedKind === kind) copiedKind = null;
			}, 1600);
		} catch {
			toolError = 'Gagal menyalin snippet ke clipboard.';
		}
	}

	function formatUnknownError(err: unknown): string {
		if (err && typeof err === 'object' && 'code' in err) {
			return formatJobError(err as JobError);
		}
		return err instanceof Error ? err.message : String(err);
	}
</script>

<div aria-label="Opsi Gambar Web & Vektor" class="space-y-3 text-xs">
	<!-- Advanced Codec & Vector Toggles -->
	<div class="flex flex-wrap items-center justify-between gap-3">
		<div class="flex flex-wrap items-center gap-4 text-ink-secondary">
			<label class="inline-flex cursor-pointer items-center gap-1.5">
				<input
					type="checkbox"
					checked={options.reversibleJxl}
					onchange={(e) =>
						onChangeOptions({ ...options, reversibleJxl: e.currentTarget.checked })}
				/>
				<span>JPG → JXL Reversibel</span>
			</label>

			<label class="inline-flex cursor-pointer items-center gap-1.5">
				<input
					type="checkbox"
					checked={options.losslessWebp}
					onchange={(e) =>
						onChangeOptions({ ...options, losslessWebp: e.currentTarget.checked })}
				/>
				<span>WebP Lossless</span>
			</label>

			<label class="inline-flex cursor-pointer items-center gap-1.5">
				<input
					type="checkbox"
					checked={options.png8}
					onchange={(e) => onChangeOptions({ ...options, png8: e.currentTarget.checked })}
				/>
				<span>PNG8 (pngquant)</span>
			</label>

			<label class="inline-flex items-center gap-2 text-ink-muted">
				<span>SVG Scale</span>
				<select
					aria-label="Skala rasterisasi SVG"
					value={options.svgScale}
					onchange={(e) =>
						onChangeOptions({ ...options, svgScale: Number(e.currentTarget.value) })}
					class="rounded-md border border-line-strong bg-canvas px-2 py-1 font-mono text-[11px] text-ink focus:border-accent focus:outline-none"
				>
					<option value={1}>1x</option>
					<option value={2}>2x (Retina)</option>
					<option value={3}>3x</option>
					<option value={4}>4x (Ultra)</option>
				</select>
			</label>
		</div>

		<!-- Responsive Srcset & Web Icon Pack Triggers -->
		<div class="flex flex-wrap items-center gap-2">
			<button
				type="button"
				disabled={busyTool !== null}
				onclick={() => void runSrcsetPack()}
				class="inline-flex items-center gap-1.5 rounded-lg border border-line-strong bg-canvas px-2.5 py-1.5 text-[11px] font-medium text-ink transition-colors hover:bg-surface-subtle disabled:opacity-50"
			>
				<ImageIcon class="h-3.5 w-3.5 text-accent" />
				{busyTool === 'srcset' ? 'Membuat srcset...' : 'Paket srcset (480–1920w)'}
			</button>

			<button
				type="button"
				disabled={busyTool !== null}
				onclick={() => void runIconPack()}
				class="inline-flex items-center gap-1.5 rounded-lg border border-line-strong bg-canvas px-2.5 py-1.5 text-[11px] font-medium text-ink transition-colors hover:bg-surface-subtle disabled:opacity-50"
			>
				<Grid2x2 class="h-3.5 w-3.5 text-accent" />
				{busyTool === 'icons' ? 'Membuat ikon...' : 'Paket Ikon Web'}
			</button>
		</div>
	</div>

	{#if toolError}
		<div class="flex items-center gap-2 rounded-lg bg-danger-soft px-3 py-2 text-[11px] text-danger">
			<AlertCircle class="h-3.5 w-3.5 shrink-0" />
			<span>{toolError}</span>
		</div>
	{/if}

	{#if srcsetResult}
		<div class="space-y-2 border-t border-line pt-3">
			<div class="flex items-center justify-between gap-2">
				<div class="flex items-center gap-2 font-medium text-ink">
					<Code2 class="h-3.5 w-3.5 text-accent" />
					<span>
						Snippet &lt;picture&gt; ({srcsetResult.variants.length} file, sumber
						{srcsetResult.sourceWidth}×{srcsetResult.sourceHeight})
					</span>
				</div>
				<button
					type="button"
					onclick={() => void copySnippet(srcsetResult!.pictureHtml, 'picture')}
					class="inline-flex items-center gap-1 rounded-md border border-line-strong bg-canvas px-2 py-1 text-[11px] text-ink-secondary hover:bg-surface-subtle hover:text-ink"
				>
					{#if copiedKind === 'picture'}
						<Check class="h-3 w-3 text-success" />
						Disalin
					{:else}
						<Copy class="h-3 w-3" />
						Salin HTML
					{/if}
				</button>
			</div>
			<pre
				class="overflow-x-auto rounded-lg border border-line bg-canvas p-2.5 font-mono text-[11px] text-ink-secondary">{srcsetResult.pictureHtml}</pre>
		</div>
	{/if}

	{#if iconPackResult}
		<div class="space-y-2 border-t border-line pt-3">
			<div class="flex items-center justify-between gap-2">
				<div class="font-medium text-ink">
					Paket Ikon Web ({iconPackResult.icons.length} ukuran · total
					{formatBytes(iconPackResult.icons.reduce((s, i) => s + i.sizeBytes, 0))})
				</div>
				<button
					type="button"
					onclick={() => void copySnippet(iconPackResult!.htmlLinks, 'icons')}
					class="inline-flex items-center gap-1 rounded-md border border-line-strong bg-canvas px-2 py-1 text-[11px] text-ink-secondary hover:bg-surface-subtle hover:text-ink"
				>
					{#if copiedKind === 'icons'}
						<Check class="h-3 w-3 text-success" />
						Disalin
					{:else}
						<Copy class="h-3 w-3" />
						Salin &lt;link&gt;
					{/if}
				</button>
			</div>
			<pre
				class="overflow-x-auto rounded-lg border border-line bg-canvas p-2.5 font-mono text-[11px] text-ink-secondary">{iconPackResult.htmlLinks}</pre>
		</div>
	{/if}
</div>
