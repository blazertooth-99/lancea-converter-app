<script lang="ts">
	import { gsap } from 'gsap';
	import {
		X,
		RotateCcw,
		Trash2,
		CheckCircle2,
		AlertTriangle,
		Ban,
		Loader2,
		ArrowRight,
		Columns2
	} from 'lucide-svelte';
	import { formatBytes, formatEta, formatJobError, type BatchQueueItem } from '$lib/types/job';

	interface Props {
		item: BatchQueueItem;
		onCancel: (jobId: string) => void;
		onRetry: (jobId: string) => void;
		onRemove: (jobId: string) => void;
		onCompare?: (item: BatchQueueItem) => void;
	}

	let { item, onCancel, onRetry, onRemove, onCompare }: Props = $props();

	let rowEl: HTMLDivElement | undefined = $state();

	$effect(() => {
		if (!rowEl) return;
		const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
		const ctx = gsap.context(() => {
			if (reduced) return;
			gsap.from(rowEl!, {
				y: 6,
				opacity: 0,
				duration: 0.18,
				ease: 'power2.out'
			});
		}, rowEl);

		return () => ctx.revert();
	});

	let progressScale = $derived(Math.max(0, Math.min(1, item.progress / 100)));
	let isActive = $derived(item.status === 'queued' || item.status === 'running');
</script>

<div
	bind:this={rowEl}
	class="rounded-lg border border-zinc-800/90 bg-zinc-900/60 px-3.5 py-2.5 transition-colors hover:border-zinc-700/90"
>
	<div class="flex items-center justify-between gap-3">
		<!-- File & Route Info -->
		<div class="flex min-w-0 flex-1 items-center gap-3">
			{#if item.thumbnailUrl}
				<img
					src={item.thumbnailUrl}
					alt={item.fileName}
					class="h-9 w-9 shrink-0 rounded border border-zinc-800 object-cover"
				/>
			{/if}

			<div class="shrink-0">
				{#if item.status === 'running'}
					<Loader2 class="h-4 w-4 animate-spin text-emerald-400" />
				{:else if item.status === 'completed'}
					<CheckCircle2 class="h-4 w-4 text-emerald-400" />
				{:else if item.status === 'failed'}
					<AlertTriangle class="h-4 w-4 text-red-400" />
				{:else if item.status === 'cancelled'}
					<Ban class="h-4 w-4 text-zinc-500" />
				{:else}
					<div class="h-2.5 w-2.5 rounded-full border border-zinc-600 bg-zinc-800"></div>
				{/if}
			</div>

			<div class="min-w-0 flex-1">
				<div class="flex items-center gap-2">
					<span class="truncate text-xs font-medium text-zinc-100" title={item.inputPath}>
						{item.fileName}
					</span>
					<span
						class="inline-flex shrink-0 items-center gap-1 rounded border border-zinc-800 bg-zinc-950 px-1.5 py-0.5 font-mono text-[10px] text-zinc-400 uppercase"
					>
						{item.extension || 'file'}
						<ArrowRight class="h-2.5 w-2.5 text-zinc-600" />
						<span class="text-emerald-400">{item.targetFormat}</span>
					</span>
					<span
						class="shrink-0 rounded border border-zinc-800 bg-zinc-950 px-1.5 py-0.5 font-mono text-[10px] text-zinc-500"
					>
						{item.pool === 'gpuAi' ? 'GPU·AI' : 'CPU'}
					</span>
					{#if item.alreadyOptimal}
						<span
							class="shrink-0 rounded border border-emerald-500/35 bg-emerald-950/40 px-1.5 py-0.5 text-[10px] font-medium text-emerald-300"
						>
							Sudah Optimal
						</span>
					{/if}
				</div>

				<div class="mt-0.5 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-[11px] text-zinc-500">
					<span class="font-mono tabular-nums">{formatBytes(item.inputBytes)}</span>
					{#if item.outputBytes !== null}
						<span class="font-mono text-zinc-300 tabular-nums">
							→ {formatBytes(item.outputBytes)}
						</span>
						<span
							class="font-mono font-medium tabular-nums {item.savedBytes >= 0
								? 'text-emerald-400'
								: 'text-amber-400'}"
						>
							({item.savedBytes >= 0 ? '-' : '+'}{Math.abs(item.savedPercent).toFixed(1)}%)
						</span>
					{/if}
					<span class="truncate text-zinc-400">{item.stage}</span>
					{#if item.status === 'running' && item.fps}
						<span class="font-mono text-emerald-400 tabular-nums">
							{item.fps.toFixed(1)} fps
						</span>
					{/if}
					{#if item.status === 'running' && item.etaSecs !== undefined && item.etaSecs !== null}
						<span class="font-mono text-zinc-300 tabular-nums">
							ETA {formatEta(item.etaSecs)}
						</span>
					{/if}
				</div>
			</div>
		</div>

		<!-- Progress % & Controls -->
		<div class="flex shrink-0 items-center gap-2">
			<span class="w-10 text-right font-mono text-xs text-zinc-300 tabular-nums">
				{Math.round(item.progress)}%
			</span>

			{#if isActive}
				<button
					type="button"
					onclick={() => onCancel(item.jobId)}
					aria-label="Batalkan job {item.fileName}"
					title="Batalkan job"
					class="inline-flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2 py-1 text-[11px] font-medium text-zinc-200 transition-colors hover:border-red-500/50 hover:bg-red-950/50 hover:text-red-300 focus-visible:ring-1 focus-visible:ring-red-500 focus-visible:outline-none"
				>
					<X class="h-3 w-3" />
					Batal
				</button>
			{:else}
				{#if item.status === 'completed' && onCompare && item.category !== 'doc' && item.category !== 'video'}
					<button
						type="button"
						onclick={() => onCompare(item)}
						aria-label="Bandingkan sebelum dan sesudah {item.fileName}"
						title="Before / After Preview"
						class="inline-flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2 py-1 text-[11px] font-medium text-zinc-200 transition-colors hover:border-emerald-500/50 hover:text-emerald-300 focus-visible:ring-1 focus-visible:ring-emerald-500 focus-visible:outline-none"
					>
						<Columns2 class="h-3 w-3" />
						Bandingkan
					</button>
				{/if}
				{#if item.status === 'failed' || item.status === 'cancelled'}
					<button
						type="button"
						onclick={() => onRetry(item.jobId)}
						aria-label="Ulangi job {item.fileName}"
						title="Ulangi job"
						class="rounded border border-zinc-800 bg-zinc-900 p-1.5 text-zinc-400 transition-colors hover:border-zinc-700 hover:text-zinc-100 focus-visible:ring-1 focus-visible:ring-emerald-500 focus-visible:outline-none"
					>
						<RotateCcw class="h-3.5 w-3.5" />
					</button>
				{/if}
				<button
					type="button"
					onclick={() => onRemove(item.jobId)}
					aria-label="Hapus {item.fileName} dari daftar"
					title="Hapus dari daftar"
					class="rounded border border-zinc-800 bg-zinc-900 p-1.5 text-zinc-400 transition-colors hover:border-zinc-700 hover:text-red-400 focus-visible:ring-1 focus-visible:ring-red-500 focus-visible:outline-none"
				>
					<Trash2 class="h-3.5 w-3.5" />
				</button>
			{/if}
		</div>
	</div>

	<!-- Real-Time GPU-Composited Progress Bar (scaleX only) -->
	<div class="mt-2 h-1 w-full overflow-hidden rounded-full bg-zinc-800">
		<div
			class="h-full w-full origin-left transition-transform duration-150 ease-out {item.status ===
			'failed'
				? 'bg-red-500'
				: item.status === 'cancelled'
					? 'bg-zinc-600'
					: 'bg-emerald-500'}"
			style="transform: scaleX({progressScale});"
		></div>
	</div>

	<!-- Real Error Detail -->
	{#if item.error && item.status === 'failed'}
		<div
			class="mt-2 rounded border border-red-500/25 bg-red-950/30 px-2.5 py-1.5 text-[11px] text-red-300"
		>
			{formatJobError(item.error)}
		</div>
	{/if}
</div>
