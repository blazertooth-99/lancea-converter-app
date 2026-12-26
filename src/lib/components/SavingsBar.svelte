<script lang="ts">
	import { HardDrive, Trash2 } from 'lucide-svelte';
	import { formatBytes } from '$lib/types/job';

	interface Props {
		totalInputBytes: number;
		totalOutputBytes: number;
		totalSavedBytes: number;
		savedMb: number;
		savedPercent: number;
		queuedCount: number;
		runningCount: number;
		completedCount: number;
		failedCount: number;
		onClearFinished: () => void;
	}

	let {
		totalInputBytes,
		totalOutputBytes,
		totalSavedBytes,
		savedMb,
		savedPercent,
		queuedCount,
		runningCount,
		completedCount,
		failedCount,
		onClearFinished
	}: Props = $props();

	let hasFinished = $derived(completedCount > 0 || failedCount > 0);
	let savedSign = $derived(totalSavedBytes >= 0 ? '' : '+');
</script>

<footer
	class="flex flex-wrap items-center justify-between gap-4 border-t border-line bg-sidebar/75 px-6 py-2.5"
>
	<!-- Savings Readout -->
	<div class="flex flex-wrap items-center gap-4">
		<div class="flex items-center gap-2.5">
			<div
				class="flex h-7 w-7 items-center justify-center rounded-lg bg-success-soft text-success"
			>
				<HardDrive class="h-3.5 w-3.5" />
			</div>
			<div class="flex items-baseline gap-2">
				<span class="text-[11px] font-medium text-ink-muted">Hemat</span>
				<span class="font-mono text-xs font-semibold text-success tabular-nums">
					{savedSign}{Math.abs(savedMb).toFixed(2)} MB
				</span>
				<span class="font-mono text-[11px] text-ink-muted tabular-nums">
					({savedPercent >= 0 ? '-' : '+'}{Math.abs(savedPercent).toFixed(1)}%)
				</span>
			</div>
		</div>

		<div class="hidden h-4 w-px bg-line sm:block"></div>

		<div class="flex items-center gap-3 font-mono text-[11px] text-ink-muted tabular-nums">
			<span>
				Asli <strong class="font-medium text-ink-secondary">{formatBytes(totalInputBytes)}</strong>
			</span>
			<span>
				Hasil <strong class="font-medium text-ink-secondary">{formatBytes(totalOutputBytes)}</strong>
			</span>
		</div>
	</div>

	<!-- Queue Status Counters & Clear Action -->
	<div class="flex items-center gap-2.5">
		<div class="flex items-center gap-1.5 font-mono text-[11px] tabular-nums">
			<span class="rounded-md bg-surface px-2 py-0.5 text-ink-secondary border border-line">
				Antri {queuedCount}
			</span>
			{#if runningCount > 0}
				<span class="rounded-md bg-accent-soft px-2 py-0.5 text-accent">
					Proses {runningCount}
				</span>
			{/if}
			<span class="rounded-md bg-success-soft px-2 py-0.5 text-success">
				Selesai {completedCount}
			</span>
			{#if failedCount > 0}
				<span class="rounded-md bg-danger-soft px-2 py-0.5 text-danger">
					Gagal {failedCount}
				</span>
			{/if}
		</div>

		{#if hasFinished}
			<button
				type="button"
				onclick={onClearFinished}
				class="inline-flex items-center gap-1.5 rounded-md border border-line bg-surface px-2.5 py-1 text-xs font-medium text-ink-secondary transition-colors hover:border-line-strong hover:text-ink focus-visible:ring-2 focus-visible:ring-accent/40 focus-visible:outline-none"
			>
				<Trash2 class="h-3.5 w-3.5" />
				Bersihkan
			</button>
		{/if}
	</div>
</footer>
