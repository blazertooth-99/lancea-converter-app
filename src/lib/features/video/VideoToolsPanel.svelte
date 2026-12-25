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
			? 'HEVC Main 10 (otomatis)'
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
				return 'Sidecar';
			case 'customPath':
				return 'Custom Binary';
			case 'systemPath':
				return 'System PATH';
			case 'missing':
				return 'Tidak Ditemukan';
		}
	}
</script>

<div aria-label="Kontrol Video & Audio" class="space-y-3.5 text-xs">
	<!-- Hardware Status Row -->
	<div class="flex flex-wrap items-center justify-between gap-2 border-b border-line pb-3">
		<div class="flex flex-wrap items-center gap-2">
			<span class="inline-flex items-center gap-1.5 font-medium text-ink">
				<Cpu class="h-3.5 w-3.5 text-accent" />
				Akselerasi
			</span>

			{#if hardware}
				{#if hardware.ffmpegFound}
					<span
						class="rounded-md bg-success-soft px-2 py-0.5 font-mono text-[11px] font-medium text-success"
					>
						{options.forceCpu ? 'CPU (Forced)' : hardware.activeBackend.toUpperCase()}
					</span>
					<span class="rounded-md bg-surface-subtle px-2 py-0.5 font-mono text-[10px] text-ink-secondary">
						{sourceLabel(hardware.binarySource)}
					</span>
					{#if hardware.lgplCompliant}
						<span class="inline-flex items-center gap-1 rounded-md bg-surface-subtle px-2 py-0.5 text-[10px] text-ink-secondary">
							<ShieldCheck class="h-3 w-3 text-success" />
							LGPL
						</span>
					{:else}
						<span class="inline-flex items-center gap-1 rounded-md bg-warn-soft px-2 py-0.5 text-[10px] text-warn">
							<AlertTriangle class="h-3 w-3" />
							Sidecar GPL Flag
						</span>
					{/if}
				{:else}
					<span class="inline-flex items-center gap-1 rounded-md bg-warn-soft px-2 py-0.5 text-[11px] text-warn">
						<AlertTriangle class="h-3 w-3" />
						FFmpeg tidak ditemukan (isi path eksternal atau pasang sidecar)
					</span>
				{/if}
			{:else}
				<span class="text-[11px] text-ink-muted">
					{isDesktop ? 'Memindai akselerasi GPU...' : 'Aktif pada aplikasi desktop Tauri'}
				</span>
			{/if}
		</div>

		<button
			type="button"
			disabled={probing || !isDesktop}
			onclick={() => void handleReprobe()}
			class="inline-flex items-center gap-1.5 rounded-lg border border-line-strong bg-canvas px-2.5 py-1 text-[11px] font-medium text-ink transition-colors hover:bg-surface-subtle disabled:opacity-50"
		>
			<RefreshCw class="h-3 w-3 {probing ? 'animate-spin' : ''}" />
			Probe GPU
		</button>
	</div>

	{#if hardware && hardware.fallbackChain.length > 0}
		<div class="flex flex-wrap items-center gap-1.5 text-[10px]">
			<span class="text-ink-muted">Fallback:</span>
			{#each hardware.fallbackChain as item, idx}
				<span
					class="rounded-md px-1.5 py-0.5 font-mono {item.available
						? 'bg-success-soft text-success'
						: 'bg-surface-subtle text-ink-muted'}"
				>
					{item.label}
				</span>
				{#if idx < hardware.fallbackChain.length - 1}
					<span class="text-ink-muted">→</span>
				{/if}
			{/each}
		</div>
	{/if}

	<!-- Encoding, Remux, GPU Filter & Frame Controls -->
	<div class="flex flex-wrap items-center gap-x-4 gap-y-2.5 text-ink-secondary">
		<label class="inline-flex items-center gap-1.5">
			<Film class="h-3.5 w-3.5 text-ink-muted" />
			<span class="text-ink-muted">Codec</span>
			<select
				aria-label="Codec video"
				value={options.codec}
				onchange={(e) =>
					onChangeOptions({ ...options, codec: e.currentTarget.value as VideoCodec })}
				class="rounded-md border border-line-strong bg-canvas px-2 py-1 font-mono text-xs text-ink focus:border-accent focus:outline-none"
			>
				<option value="h264">H.264</option>
				<option value="hevc">HEVC (H.265)</option>
				<option value="av1">AV1</option>
				<option value="vp9">VP9 (WebM)</option>
			</select>
		</label>

		<label class="inline-flex items-center gap-1.5">
			<Sliders class="h-3.5 w-3.5 text-ink-muted" />
			<span class="text-ink-muted">Resolusi</span>
			<select
				aria-label="Skala tinggi video"
				value={options.scaleHeight ?? ''}
				onchange={(e) =>
					onChangeOptions({
						...options,
						scaleHeight: e.currentTarget.value ? Number(e.currentTarget.value) : null
					})}
				class="rounded-md border border-line-strong bg-canvas px-2 py-1 font-mono text-xs text-ink focus:border-accent focus:outline-none"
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
			/>
			<span>10-bit ({effectiveCodecLabel})</span>
		</label>

		<label class="inline-flex cursor-pointer items-center gap-1.5">
			<input
				type="checkbox"
				checked={options.useGpuFilters}
				onchange={(e) =>
					onChangeOptions({ ...options, useGpuFilters: e.currentTarget.checked })}
			/>
			<span>Filter GPU</span>
		</label>

		<label class="inline-flex cursor-pointer items-center gap-1.5">
			<input
				type="checkbox"
				checked={options.stripMetadata}
				onchange={(e) =>
					onChangeOptions({ ...options, stripMetadata: e.currentTarget.checked })}
			/>
			<span>Hapus Metadata</span>
		</label>

		<label class="inline-flex cursor-pointer items-center gap-1.5">
			<input
				type="checkbox"
				checked={options.compressAudioOnRemux}
				onchange={(e) =>
					onChangeOptions({ ...options, compressAudioOnRemux: e.currentTarget.checked })}
			/>
			<span>Kompres Audio saat Remux</span>
		</label>

		<label class="inline-flex cursor-pointer items-center gap-1.5">
			<input
				type="checkbox"
				checked={options.forceCpu}
				onchange={(e) =>
					onChangeOptions({ ...options, forceCpu: e.currentTarget.checked })}
			/>
			<span>Paksa CPU</span>
		</label>
	</div>

	<!-- Frame Extraction & Optional External FFmpeg Path -->
	<div class="flex flex-wrap items-center justify-between gap-3 border-t border-line pt-3">
		<div class="flex flex-wrap items-center gap-3 text-ink-secondary">
			{#if targetFormat === 'webp'}
				<label class="inline-flex cursor-pointer items-center gap-1.5">
					<input
						type="checkbox"
						checked={options.extractFrame}
						onchange={(e) =>
							onChangeOptions({ ...options, extractFrame: e.currentTarget.checked })}
					/>
					<span>Ekstrak 1 Frame Thumbnail</span>
				</label>
			{/if}

			{#if isFrameTarget}
				<label class="inline-flex items-center gap-1.5 text-ink-muted">
					<span>Timestamp (detik)</span>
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
						class="w-20 rounded-md border border-line-strong bg-canvas px-2 py-0.5 font-mono text-xs text-ink tabular-nums focus:border-accent focus:outline-none"
					/>
				</label>
			{/if}
		</div>

		<label class="flex min-w-0 flex-1 items-center justify-end gap-2 text-ink-muted">
			<span class="shrink-0 text-[11px]">FFmpeg Eksternal</span>
			<input
				type="text"
				placeholder="Otomatis (sidecar / PATH)"
				value={options.customFfmpegPath}
				onchange={(e) =>
					onChangeOptions({ ...options, customFfmpegPath: e.currentTarget.value.trim() })}
				class="w-60 max-w-full rounded-md border border-line bg-canvas px-2.5 py-1 font-mono text-[11px] text-ink placeholder:text-ink-muted focus:border-accent focus:outline-none"
			/>
		</label>
	</div>
</div>
