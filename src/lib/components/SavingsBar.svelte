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
	class="flex flex-wrap items-center justify-between gap-4 border-t border-zinc-800/90 bg-zinc-950 px-5 py-3"
>
	<!-- Savings Calculator -->
	<div class="flex flex-wrap items-center gap-5">
		<div class="flex items-center gap-2.5">
			<div
				class="flex h-8 w-8 items-center justify-center rounded-md border border-zinc-800 bg-zinc-900 text-emerald-400"
			>
				<HardDrive class="h-4 w-4" />
			</div>
			<div>
				<div class="text-[10px] font-medium tracking-wider text-zinc-500 uppercase">
					Total Hemat Ukuran
				</div>
				<div class="flex items-baseline gap-2 font-mono tabular-nums">
					<span class="text-sm font-semibold text-emerald-400">
						{savedSign}{Math.abs(savedMb).toFixed(2)} MB
					</span>
					<span class="text-xs text-zinc-400">
						({savedPercent >= 0 ? '-' : '+'}{Math.abs(savedPercent).toFixed(1)}%)
					</span>
				</div>
			</div>
		</div>

		<div class="hidden h-7 w-px bg-zinc-800 sm:block"></div>

		<div class="flex items-center gap-4 font-mono text-xs text-zinc-400 tabular-nums">
			<div>
				<span class="text-zinc-500">Asli:</span>
				<span class="ml-1 text-zinc-200">{formatBytes(totalInputBytes)}</span>
			</div>
			<div>
				<span class="text-zinc-500">Hasil:</span>
				<span class="ml-1 text-zinc-200">{formatBytes(totalOutputBytes)}</span>
			</div>
		</div>
	</div>

	<!-- Queue Status Counters & Clear Action -->
	<div class="flex items-center gap-3">
		<div class="flex items-center gap-2 font-mono text-[11px] tabular-nums">
			<span class="rounded border border-zinc-800 bg-zinc-900 px-2 py-0.5 text-zinc-300">
				Antri {queuedCount}
			</span>
			{#if runningCount > 0}
				<span
					class="rounded border border-emerald-500/30 bg-emerald-950/40 px-2 py-0.5 text-emerald-300"
				>
					Proses {runningCount}
				</span>
			{/if}
			<span class="rounded border border-zinc-800 bg-zinc-900 px-2 py-0.5 text-emerald-400">
				Selesai {completedCount}
			</span>
			{#if failedCount > 0}
				<span class="rounded border border-red-500/30 bg-red-950/40 px-2 py-0.5 text-red-400">
					Gagal {failedCount}
				</span>
			{/if}
		</div>

		{#if hasFinished}
			<button
				type="button"
				onclick={onClearFinished}
				class="inline-flex items-center gap-1.5 rounded-md border border-zinc-800 bg-zinc-900 px-2.5 py-1 text-xs text-zinc-300 transition-colors hover:border-zinc-700 hover:bg-zinc-800 hover:text-zinc-100 focus-visible:ring-1 focus-visible:ring-emerald-500 focus-visible:outline-none"
			>
				<Trash2 class="h-3.5 w-3.5" />
				Bersihkan
			</button>
		{/if}
	</div>
</footer>
