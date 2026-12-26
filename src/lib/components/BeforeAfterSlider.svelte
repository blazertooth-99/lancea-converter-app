<script lang="ts">
	import { gsap } from 'gsap';
	import { X, Columns2 } from 'lucide-svelte';
	import { animateEnter } from '$lib/utils/motion';
	import { formatBytes } from '$lib/types/job';

	interface Props {
		title: string;
		beforeSrc: string;
		afterSrc: string;
		beforeLabel?: string;
		afterLabel?: string;
		beforeBytes?: number;
		afterBytes?: number | null;
		onClose: () => void;
	}

	let {
		title,
		beforeSrc,
		afterSrc,
		beforeLabel = 'Sebelum',
		afterLabel = 'Sesudah',
		beforeBytes,
		afterBytes,
		onClose
	}: Props = $props();

	let splitPercent = $state(50);
	let isDragging = $state(false);
	let modalEl: HTMLDivElement | undefined = $state();
	let stageEl: HTMLDivElement | undefined = $state();

	$effect(() => {
		if (!modalEl) return;
		const ctx = gsap.context(() => {
			animateEnter(modalEl!, { y: 8, scale: 0.985, duration: 0.2 });
		}, modalEl);
		return () => ctx.revert();
	});

	function updateSplitFromClientX(clientX: number): void {
		if (!stageEl) return;
		const rect = stageEl.getBoundingClientRect();
		if (rect.width <= 0) return;
		const ratio = ((clientX - rect.left) / rect.width) * 100;
		splitPercent = Math.max(0, Math.min(100, ratio));
	}

	function handlePointerDown(event: PointerEvent): void {
		isDragging = true;
		(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
		updateSplitFromClientX(event.clientX);
	}

	function handlePointerMove(event: PointerEvent): void {
		if (!isDragging) return;
		updateSplitFromClientX(event.clientX);
	}

	function handlePointerUp(): void {
		isDragging = false;
	}

	function handleStageKeyDown(event: KeyboardEvent): void {
		if (event.key === 'ArrowLeft') {
			event.preventDefault();
			splitPercent = Math.max(0, splitPercent - 2);
		} else if (event.key === 'ArrowRight') {
			event.preventDefault();
			splitPercent = Math.min(100, splitPercent + 2);
		}
	}
</script>

<div
	role="dialog"
	aria-modal="true"
	aria-label="Perbandingan Sebelum dan Sesudah"
	style="background-color: var(--modal-scrim);"
	class="fixed inset-0 z-50 flex items-center justify-center p-4"
>
	<div
		bind:this={modalEl}
		style="box-shadow: var(--shadow-modal);"
		class="flex max-h-[90vh] w-full max-w-4xl flex-col overflow-hidden rounded-xl border border-line bg-surface"
	>
		<!-- Header -->
		<div class="flex items-center justify-between border-b border-line px-4 py-3">
			<div class="flex min-w-0 items-center gap-2">
				<Columns2 class="h-4 w-4 shrink-0 text-accent" />
				<span class="truncate text-xs font-semibold text-ink">{title}</span>
			</div>

			<div class="flex items-center gap-2">
				<div class="flex items-center gap-1 font-mono text-[10px]">
					<button
						type="button"
						onclick={() => (splitPercent = 0)}
						class="rounded-md border border-line bg-canvas px-2 py-0.5 text-ink-secondary transition-colors hover:border-line-strong hover:text-ink"
					>
						0%
					</button>
					<button
						type="button"
						onclick={() => (splitPercent = 50)}
						class="rounded-md border border-line bg-canvas px-2 py-0.5 text-ink-secondary transition-colors hover:border-line-strong hover:text-ink"
					>
						50%
					</button>
					<button
						type="button"
						onclick={() => (splitPercent = 100)}
						class="rounded-md border border-line bg-canvas px-2 py-0.5 text-ink-secondary transition-colors hover:border-line-strong hover:text-ink"
					>
						100%
					</button>
				</div>
				<button
					type="button"
					onclick={onClose}
					aria-label="Tutup perbandingan"
					class="rounded-md border border-line bg-canvas p-1 text-ink-muted transition-colors hover:border-line-strong hover:text-ink focus-visible:ring-2 focus-visible:ring-accent/40 focus-visible:outline-none"
				>
					<X class="h-4 w-4" />
				</button>
			</div>
		</div>

		<!-- Interactive Comparison Stage -->
		<div
			bind:this={stageEl}
			role="slider"
			tabindex="0"
			aria-label="Geser perbandingan sebelum dan sesudah"
			aria-valuemin={0}
			aria-valuemax={100}
			aria-valuenow={Math.round(splitPercent)}
			onpointerdown={handlePointerDown}
			onpointermove={handlePointerMove}
			onpointerup={handlePointerUp}
			onkeydown={handleStageKeyDown}
			class="relative aspect-16/10 w-full cursor-ew-resize overflow-hidden bg-canvas select-none focus-visible:ring-2 focus-visible:ring-accent/40 focus-visible:outline-none"
		>
			<!-- After Layer (Base) -->
			<img
				src={afterSrc}
				alt={afterLabel}
				draggable="false"
				class="pointer-events-none absolute inset-0 h-full w-full object-contain"
			/>

			<!-- Before Layer (Clipped) -->
			<img
				src={beforeSrc}
				alt={beforeLabel}
				draggable="false"
				style="clip-path: inset(0 {100 - splitPercent}% 0 0);"
				class="pointer-events-none absolute inset-0 h-full w-full object-contain"
			/>

			<!-- Divider Line & Handle -->
			<div
				style="transform: translateX({splitPercent}%);"
				class="pointer-events-none absolute inset-y-0 left-0 w-full"
			>
				<div class="relative h-full w-0.5 -translate-x-1/2 bg-accent">
					<div
						class="absolute top-1/2 left-1/2 flex h-7 w-7 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full border border-accent bg-surface text-[10px] font-bold text-accent shadow-sm"
					>
						↔
					</div>
				</div>
			</div>

			<!-- Corner Badges -->
			<div
				class="pointer-events-none absolute top-3 left-3 rounded-md border border-line bg-surface/95 px-2.5 py-1 font-mono text-[11px] text-ink tabular-nums shadow-xs"
			>
				{beforeLabel}
				{#if beforeBytes !== undefined}
					· {formatBytes(beforeBytes)}
				{/if}
			</div>

			<div
				class="pointer-events-none absolute top-3 right-3 rounded-md border border-accent/30 bg-surface/95 px-2.5 py-1 font-mono text-[11px] text-accent tabular-nums shadow-xs"
			>
				{afterLabel}
				{#if afterBytes !== undefined && afterBytes !== null}
					· {formatBytes(afterBytes)}
				{/if}
			</div>
		</div>

		<!-- Accessible Range Fallback -->
		<div class="flex items-center gap-3 border-t border-line px-4 py-2.5 text-xs text-ink-muted">
			<span>Geser</span>
			<input
				type="range"
				min="0"
				max="100"
				step="0.5"
				aria-label="Posisi slider before after"
				bind:value={splitPercent}
				class="h-1 flex-1"
			/>
			<span class="w-10 text-right font-mono text-ink-secondary tabular-nums">
				{Math.round(splitPercent)}%
			</span>
		</div>
	</div>
</div>
