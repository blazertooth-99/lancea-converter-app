<script lang="ts">
	import { Cpu, RefreshCw, ShieldCheck, AlertTriangle, Film, Sliders } from 'lucide-svelte';
	import type { VideoCodec, VideoEngineOptions, VideoHardwareReport } from '$lib/types/job';

	interface Props {
		options: VideoEngineOptions;
		hardware: VideoHardwareReport | null;
		targetFormat: string;
		isDesktop: boolean;
		onChangeOptions: (next: VideoEngineOptions) => void;
		onRefreshHardware: (forceRefresh: boolean) => Promise<void>;
	}

	let {
		options,
		hardware,
		targetFormat,
		isDesktop,
		onChangeOptions,
		onRefreshHardware
	}: Props = $props();

	let probing = $state(false);

	let isFrameTarget = $derived(
		targetFormat === 'jpg' || (targetFormat === 'webp' && options.extractFrame)
	);
	let effectiveCodecLabel = $derived(
		options.bitDepth10 && options.codec === 'h264'
			? 'HEVC Main 10 (auto-routed)'
			: options.codec.toUpperCase()
	);

	async function handleReprobe(): Promise<void> {
		probing = true;
		try {
			await onRefreshHardware(true);
		} finally {
			probing = false;
		}
	}

	function sourceLabel(source: VideoHardwareReport['binarySource']): string {
		switch (source) {
			case 'sidecar':
				return 'Sidecar externalBin';
			case 'customPath':
				return 'Custom Binary';
			case 'systemPath':
				return 'System PATH';
			case 'missing':
				return 'Tidak Ditemukan';
		}
	}
</script>

<section
	aria-label="Video & Audio Engine Controls"
	class="space-y-3 rounded-lg border border-zinc-800/90 bg-zinc-900/40 p-3.5"
>
	<!-- Hardware Probing & Fallback Chain Status -->
	<div class="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800/80 pb-2.5">
		<div class="flex flex-wrap items-center gap-2 text-xs">
			<span class="inline-flex items-center gap-1.5 font-medium text-zinc-200">
				<Cpu class="h-3.5 w-3.5 text-emerald-400" />
				HWAccel:
			</span>

			{#if hardware}
				{#if hardware.ffmpegFound}
					<span
						class="rounded border border-emerald-500/35 bg-emerald-950/40 px-2 py-0.5 font-mono text-[11px] text-emerald-300"
					>
						{options.forceCpu ? 'CPU (Forced)' : hardware.activeBackend.toUpperCase()}
					</span>
					<span
						class="rounded border border-zinc-800 bg-zinc-950 px-1.5 py-0.5 font-mono text-[10px] text-zinc-400"
					>
						{sourceLabel(hardware.binarySource)}
					</span>
					{#if hardware.lgplCompliant}
						<span
							class="inline-flex items-center gap-1 rounded border border-zinc-800 bg-zinc-950 px-1.5 py-0.5 text-[10px] text-zinc-400"
						>
							<ShieldCheck class="h-3 w-3 text-emerald-400" />
							LGPL OK
						</span>
					{:else}
						<span
							class="inline-flex items-center gap-1 rounded border border-amber-500/35 bg-amber-950/30 px-1.5 py-0.5 text-[10px] text-amber-300"
						>
							<AlertTriangle class="h-3 w-3" />
							Sidecar GPL Flag
						</span>
					{/if}
				{:else}
					<span
						class="inline-flex items-center gap-1 rounded border border-amber-500/35 bg-amber-950/30 px-2 py-0.5 text-[11px] text-amber-300"
					>
						<AlertTriangle class="h-3 w-3" />
						FFmpeg tidak ditemukan (isi path eksternal atau tempatkan sidecar)
					</span>
				{/if}
			{:else}
				<span class="text-[11px] text-zinc-500">
					{isDesktop ? 'Memindai akselerasi GPU...' : 'Preview mode (butuh Tauri desktop)'}
				</span>
			{/if}
		</div>

		<button
			type="button"
			disabled={probing || !isDesktop}
			onclick={() => void handleReprobe()}
			class="inline-flex items-center gap-1.5 rounded border border-zinc-700 bg-zinc-800 px-2 py-1 text-[11px] font-medium text-zinc-200 transition-colors hover:bg-zinc-700 disabled:opacity-50"
		>
			<RefreshCw class="h-3 w-3 {probing ? 'animate-spin' : ''}" />
			Probe GPU
		</button>
	</div>

	{#if hardware && hardware.fallbackChain.length > 0}
		<div class="flex flex-wrap items-center gap-1.5 text-[10px]">
			<span class="text-zinc-500">Rantai Fallback:</span>
			{#each hardware.fallbackChain as item, idx}
				<span
					class="rounded border px-1.5 py-0.5 font-mono {item.available
						? 'border-emerald-500/35 bg-emerald-950/30 text-emerald-300'
						: 'border-zinc-800 bg-zinc-950/70 text-zinc-600'}"
				>
					{item.label}
				</span>
				{#if idx < hardware.fallbackChain.length - 1}
					<span class="text-zinc-600">→</span>
				{/if}
			{/each}
		</div>
	{/if}

	<!-- Encoding, Remux, GPU Filter & Frame Controls -->
	<div class="flex flex-wrap items-center gap-x-4 gap-y-2 text-xs text-zinc-300">
		<label class="inline-flex items-center gap-1.5 text-zinc-400">
			<Film class="h-3.5 w-3.5 text-zinc-500" />
			<span>Codec</span>
			<select
				aria-label="Codec video"
				value={options.codec}
				onchange={(e) =>
					onChangeOptions({ ...options, codec: e.currentTarget.value as VideoCodec })}
				class="rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 font-mono text-xs text-zinc-100 focus:border-emerald-500 focus:outline-none"
			>
				<option value="h264">H.264</option>
				<option value="hevc">HEVC (H.265)</option>
				<option value="av1">AV1</option>
				<option value="vp9">VP9 (WebM)</option>
			</select>
		</label>

		<label class="inline-flex items-center gap-1.5 text-zinc-400">
			<Sliders class="h-3.5 w-3.5 text-zinc-500" />
			<span>Resolusi</span>
			<select
				aria-label="Skala tinggi video"
				value={options.scaleHeight ?? ''}
				onchange={(e) =>
					onChangeOptions({
						...options,
						scaleHeight: e.currentTarget.value ? Number(e.currentTarget.value) : null
					})}
				class="rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 font-mono text-xs text-zinc-100 focus:border-emerald-500 focus:outline-none"
			>
				<option value="">Asli</option>
				<option value="2160">2160p (4K)</option>
				<option value="1080">1080p</option>
				<option value="720">720p</option>
				<option value="480">480p</option>
			</select>
		</label>

		<label class="inline-flex cursor-pointer items-center gap-1.5">
			<input
				type="checkbox"
				checked={options.bitDepth10}
				onchange={(e) =>
					onChangeOptions({ ...options, bitDepth10: e.currentTarget.checked })}
				class="accent-emerald-500"
			/>
			<span>10-bit ({effectiveCodecLabel})</span>
		</label>

		<label class="inline-flex cursor-pointer items-center gap-1.5">
			<input
				type="checkbox"
				checked={options.useGpuFilters}
				onchange={(e) =>
					onChangeOptions({ ...options, useGpuFilters: e.currentTarget.checked })}
				class="accent-emerald-500"
			/>
			<span>Filter GPU (-hwaccel_output_format)</span>
		</label>

		<label class="inline-flex cursor-pointer items-center gap-1.5">
			<input
				type="checkbox"
				checked={options.stripMetadata}
				onchange={(e) =>
					onChangeOptions({ ...options, stripMetadata: e.currentTarget.checked })}
				class="accent-emerald-500"
			/>
			<span>Hapus Metadata</span>
		</label>

		<label class="inline-flex cursor-pointer items-center gap-1.5">
			<input
				type="checkbox"
				checked={options.compressAudioOnRemux}
				onchange={(e) =>
					onChangeOptions({ ...options, compressAudioOnRemux: e.currentTarget.checked })}
				class="accent-emerald-500"
			/>
			<span>Kompres Audio saat Remux</span>
		</label>

		<label class="inline-flex cursor-pointer items-center gap-1.5">
			<input
				type="checkbox"
				checked={options.forceCpu}
				onchange={(e) =>
					onChangeOptions({ ...options, forceCpu: e.currentTarget.checked })}
				class="accent-emerald-500"
			/>
			<span>Paksa CPU</span>
		</label>
	</div>

	<!-- Frame Extraction & Optional External FFmpeg Path -->
	<div class="flex flex-wrap items-center justify-between gap-3 border-t border-zinc-800/70 pt-2.5 text-xs">
		<div class="flex flex-wrap items-center gap-3 text-zinc-300">
			{#if targetFormat === 'webp'}
				<label class="inline-flex cursor-pointer items-center gap-1.5">
					<input
						type="checkbox"
						checked={options.extractFrame}
						onchange={(e) =>
							onChangeOptions({ ...options, extractFrame: e.currentTarget.checked })}
						class="accent-emerald-500"
					/>
					<span>Ekstrak 1 Frame Thumbnail (bukan WebP animasi)</span>
				</label>
			{/if}

			{#if isFrameTarget}
				<label class="inline-flex items-center gap-1.5 text-zinc-400">
					<span>Timestamp Frame (detik)</span>
					<input
						type="number"
						min="0"
						step="0.5"
						value={options.frameTimestampSecs}
						onchange={(e) =>
							onChangeOptions({
								...options,
								frameTimestampSecs: Math.max(0, Number(e.currentTarget.value) || 0)
							})}
						class="w-20 rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 font-mono text-xs text-zinc-100 tabular-nums focus:border-emerald-500 focus:outline-none"
					/>
				</label>
			{/if}
		</div>

		<label class="flex min-w-0 flex-1 items-center justify-end gap-2 text-zinc-400">
			<span class="shrink-0 text-[11px]">FFmpeg Eksternal (Opsional):</span>
			<input
				type="text"
				placeholder="Otomatis (sidecar / PATH)"
				value={options.customFfmpegPath}
				onchange={(e) =>
					onChangeOptions({ ...options, customFfmpegPath: e.currentTarget.value.trim() })}
				class="w-60 max-w-full rounded border border-zinc-800 bg-zinc-950 px-2 py-1 font-mono text-[11px] text-zinc-200 placeholder:text-zinc-600 focus:border-emerald-500 focus:outline-none"
			/>
		</label>
	</div>
</section>
