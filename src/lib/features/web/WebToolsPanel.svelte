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

<section
	aria-label="Web Image & Vector Controls"
	class="space-y-3 rounded-lg border border-zinc-800/90 bg-zinc-900/40 p-3.5"
>
	<!-- Advanced Codec & Vector Toggles -->
	<div class="flex flex-wrap items-center justify-between gap-3">
		<div class="flex flex-wrap items-center gap-4 text-xs text-zinc-300">
			<label class="inline-flex cursor-pointer items-center gap-1.5">
				<input
					type="checkbox"
					checked={options.reversibleJxl}
					onchange={(e) =>
						onChangeOptions({ ...options, reversibleJxl: e.currentTarget.checked })}
					class="accent-emerald-500"
				/>
				<span>JPG → JXL Reversibel</span>
			</label>

			<label class="inline-flex cursor-pointer items-center gap-1.5">
				<input
					type="checkbox"
					checked={options.losslessWebp}
					onchange={(e) =>
						onChangeOptions({ ...options, losslessWebp: e.currentTarget.checked })}
					class="accent-emerald-500"
				/>
				<span>WebP Lossless</span>
			</label>

			<label class="inline-flex cursor-pointer items-center gap-1.5">
				<input
					type="checkbox"
					checked={options.png8}
					onchange={(e) => onChangeOptions({ ...options, png8: e.currentTarget.checked })}
					class="accent-emerald-500"
				/>
				<span>PNG8 (pngquant)</span>
			</label>

			<label class="inline-flex items-center gap-1.5 text-zinc-400">
				<span>SVG Scale</span>
				<select
					aria-label="Skala rasterisasi SVG"
					value={options.svgScale}
					onchange={(e) =>
						onChangeOptions({ ...options, svgScale: Number(e.currentTarget.value) })}
					class="rounded border border-zinc-700 bg-zinc-950 px-1.5 py-0.5 font-mono text-[11px] text-zinc-100 focus:border-emerald-500 focus:outline-none"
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
				class="inline-flex items-center gap-1.5 rounded-md border border-zinc-700 bg-zinc-800 px-2.5 py-1 text-[11px] font-medium text-zinc-200 transition-colors hover:bg-zinc-700 disabled:opacity-50"
			>
				<ImageIcon class="h-3.5 w-3.5 text-emerald-400" />
				{busyTool === 'srcset' ? 'Membuat srcset...' : 'Paket srcset (480–1920w)'}
			</button>

			<button
				type="button"
				disabled={busyTool !== null}
				onclick={() => void runIconPack()}
				class="inline-flex items-center gap-1.5 rounded-md border border-zinc-700 bg-zinc-800 px-2.5 py-1 text-[11px] font-medium text-zinc-200 transition-colors hover:bg-zinc-700 disabled:opacity-50"
			>
				<Grid2x2 class="h-3.5 w-3.5 text-emerald-400" />
				{busyTool === 'icons' ? 'Membuat ikon...' : 'Paket Ikon Web'}
			</button>
		</div>
	</div>

	{#if toolError}
		<div
			class="flex items-center gap-2 rounded border border-red-500/30 bg-red-950/30 px-2.5 py-1.5 text-[11px] text-red-300"
		>
			<AlertCircle class="h-3.5 w-3.5 shrink-0" />
			<span>{toolError}</span>
		</div>
	{/if}

	{#if srcsetResult}
		<div class="space-y-2 rounded-md border border-zinc-800 bg-zinc-950/80 p-3">
			<div class="flex items-center justify-between gap-2">
				<div class="flex items-center gap-2 text-xs font-medium text-zinc-200">
					<Code2 class="h-3.5 w-3.5 text-emerald-400" />
					<span>
						Snippet &lt;picture&gt; ({srcsetResult.variants.length} file, sumber
						{srcsetResult.sourceWidth}×{srcsetResult.sourceHeight})
					</span>
				</div>
				<button
					type="button"
					onclick={() => void copySnippet(srcsetResult!.pictureHtml, 'picture')}
					class="inline-flex items-center gap-1 rounded border border-zinc-700 bg-zinc-900 px-2 py-0.5 text-[11px] text-zinc-200 hover:bg-zinc-800"
				>
					{#if copiedKind === 'picture'}
						<Check class="h-3 w-3 text-emerald-400" />
						Disalin
					{:else}
						<Copy class="h-3 w-3" />
						Salin HTML
					{/if}
				</button>
			</div>
			<pre
				class="overflow-x-auto rounded border border-zinc-800/80 bg-zinc-900/70 p-2 font-mono text-[11px] text-zinc-300">{srcsetResult.pictureHtml}</pre>
		</div>
	{/if}

	{#if iconPackResult}
		<div class="space-y-2 rounded-md border border-zinc-800 bg-zinc-950/80 p-3">
			<div class="flex items-center justify-between gap-2">
				<div class="text-xs font-medium text-zinc-200">
					Paket Ikon Web ({iconPackResult.icons.length} ukuran · total
					{formatBytes(iconPackResult.icons.reduce((s, i) => s + i.sizeBytes, 0))})
				</div>
				<button
					type="button"
					onclick={() => void copySnippet(iconPackResult!.htmlLinks, 'icons')}
					class="inline-flex items-center gap-1 rounded border border-zinc-700 bg-zinc-900 px-2 py-0.5 text-[11px] text-zinc-200 hover:bg-zinc-800"
				>
					{#if copiedKind === 'icons'}
						<Check class="h-3 w-3 text-emerald-400" />
						Disalin
					{:else}
						<Copy class="h-3 w-3" />
						Salin &lt;link&gt;
					{/if}
				</button>
			</div>
			<pre
				class="overflow-x-auto rounded border border-zinc-800/80 bg-zinc-900/70 p-2 font-mono text-[11px] text-zinc-300">{iconPackResult.htmlLinks}</pre>
		</div>
	{/if}
</section>
