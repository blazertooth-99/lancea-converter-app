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
	import { animateEnter } from '$lib/utils/motion';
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
		const ctx = gsap.context(() => {
			animateEnter(rowEl!, { y: 6, duration: 0.18 });
		}, rowEl);

		return () => ctx.revert();
	});

	let progressScale = $derived(Math.max(0, Math.min(1, item.progress / 100)));
	let isActive = $derived(item.status === 'queued' || item.status === 'running');
</script>

<div
	bind:this={rowEl}
	class="rounded-xl border border-line bg-surface px-4 py-3 transition-colors hover:border-line-strong"
>
	<div class="flex items-center justify-between gap-3">
		<!-- File & Route Info -->
		<div class="flex min-w-0 flex-1 items-center gap-3">
			{#if item.thumbnailUrl}
				<img
					src={item.thumbnailUrl}
					alt={item.fileName}
					class="h-9 w-9 shrink-0 rounded-lg border border-line object-cover"
				/>
			{/if}

			<div class="shrink-0">
				{#if item.status === 'running'}
					<Loader2 class="h-4 w-4 animate-spin text-accent" />
				{:else if item.status === 'completed'}
					<CheckCircle2 class="h-4 w-4 text-success" />
				{:else if item.status === 'failed'}
					<AlertTriangle class="h-4 w-4 text-danger" />
				{:else if item.status === 'cancelled'}
					<Ban class="h-4 w-4 text-ink-muted" />
				{:else}
					<div class="h-2.5 w-2.5 rounded-full border border-line-strong bg-surface-subtle"></div>
				{/if}
			</div>

			<div class="min-w-0 flex-1">
				<div class="flex items-center gap-2">
					<span class="truncate text-xs font-medium text-ink" title={item.inputPath}>
						{item.fileName}
					</span>
					<span
						class="inline-flex shrink-0 items-center gap-1 rounded-md bg-surface-subtle px-1.5 py-0.5 font-mono text-[10px] text-ink-secondary uppercase"
					>
						{item.extension || 'file'}
						<ArrowRight class="h-2.5 w-2.5 text-ink-muted" />
						<span class="font-medium text-accent">{item.targetFormat}</span>
					</span>
					{#if item.alreadyOptimal}
						<span
							class="shrink-0 rounded-full bg-success-soft px-2 py-0.5 text-[10px] font-medium text-success"
						>
							Optimal
						</span>
					{/if}
				</div>

				<div class="mt-0.5 flex flex-wrap items-center gap-x-2.5 gap-y-0.5 text-[11px] text-ink-muted">
					<span class="font-mono tabular-nums">{formatBytes(item.inputBytes)}</span>
					{#if item.outputBytes !== null}
						<span class="font-mono text-ink-secondary tabular-nums">
							→ {formatBytes(item.outputBytes)}
						</span>
						<span
							class="font-mono font-medium tabular-nums {item.savedBytes >= 0
								? 'text-success'
								: 'text-warn'}"
						>
							({item.savedBytes >= 0 ? '-' : '+'}{Math.abs(item.savedPercent).toFixed(1)}%)
						</span>
					{/if}
					<span class="truncate text-ink-muted">{item.stage}</span>
					{#if item.status === 'running' && item.fps}
						<span class="font-mono text-accent tabular-nums">
							{item.fps.toFixed(1)} fps
						</span>
					{/if}
					{#if item.status === 'running' && item.etaSecs !== undefined && item.etaSecs !== null}
						<span class="font-mono text-ink-secondary tabular-nums">
							ETA {formatEta(item.etaSecs)}
						</span>
					{/if}
				</div>
			</div>
		</div>

		<!-- Progress % & Controls -->
		<div class="flex shrink-0 items-center gap-2">
			<span class="w-10 text-right font-mono text-xs text-ink-secondary tabular-nums">
				{Math.round(item.progress)}%
			</span>

			{#if isActive}
				<button
					type="button"
					onclick={() => onCancel(item.jobId)}
					aria-label="Batalkan job {item.fileName}"
					title="Batalkan job"
					class="inline-flex items-center gap-1 rounded-md border border-line bg-surface-subtle px-2 py-1 text-[11px] font-medium text-ink-secondary transition-colors hover:border-danger/35 hover:bg-danger-soft hover:text-danger focus-visible:ring-2 focus-visible:ring-danger/40 focus-visible:outline-none"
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
						title="Bandingkan hasil"
						class="inline-flex items-center gap-1 rounded-md border border-line bg-surface-subtle px-2 py-1 text-[11px] font-medium text-ink-secondary transition-colors hover:border-accent/40 hover:bg-accent-soft hover:text-accent focus-visible:ring-2 focus-visible:ring-accent/40 focus-visible:outline-none"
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
						class="rounded-md border border-line bg-canvas p-1.5 text-ink-muted transition-colors hover:border-line-strong hover:text-ink focus-visible:ring-2 focus-visible:ring-accent/40 focus-visible:outline-none"
					>
						<RotateCcw class="h-3.5 w-3.5" />
					</button>
				{/if}
				<button
					type="button"
					onclick={() => onRemove(item.jobId)}
					aria-label="Hapus {item.fileName} dari daftar"
					title="Hapus dari daftar"
					class="rounded-md border border-line bg-canvas p-1.5 text-ink-muted transition-colors hover:border-danger/35 hover:bg-danger-soft hover:text-danger focus-visible:ring-2 focus-visible:ring-danger/40 focus-visible:outline-none"
				>
					<Trash2 class="h-3.5 w-3.5" />
				</button>
			{/if}
		</div>
	</div>

	<!-- Real-Time GPU-Composited Progress Bar (scaleX only) -->
	<div class="mt-2.5 h-1 w-full overflow-hidden rounded-full bg-surface-subtle">
		<div
			class="h-full w-full origin-left transition-transform duration-150 ease-out {item.status ===
			'failed'
				? 'bg-danger'
				: item.status === 'cancelled'
					? 'bg-line-strong'
					: item.status === 'completed'
						? 'bg-success'
						: 'bg-accent'}"
			style="transform: scaleX({progressScale});"
		></div>
	</div>

	<!-- Real Error Detail -->
	{#if item.error && item.status === 'failed'}
		<div class="mt-2 rounded-md bg-danger-soft px-2.5 py-1.5 text-[11px] text-danger">
			{formatJobError(item.error)}
		</div>
	{/if}
</div>
