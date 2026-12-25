<script lang="ts">
	import { gsap } from 'gsap';
	import { Upload, FolderOpen } from 'lucide-svelte';
	import { prefersReducedMotion } from '$lib/utils/motion';

	interface Props {
		categoryLabel: string;
		acceptedExtensions: string[];
		isDragOver: boolean;
		compact?: boolean;
		onPickFiles: () => void;
	}

	let {
		categoryLabel,
		acceptedExtensions,
		isDragOver,
		compact = false,
		onPickFiles
	}: Props = $props();

	let zoneEl: HTMLDivElement | undefined = $state();
	let zoneCtx: gsap.Context | null = null;

	$effect(() => {
		const el = zoneEl;
		if (!el) return;
		const ctx = gsap.context(() => {}, el);
		zoneCtx = ctx;
		return () => {
			ctx.revert();
			if (zoneCtx === ctx) zoneCtx = null;
		};
	});

	$effect(() => {
		const el = zoneEl;
		const active = isDragOver;
		if (!el || !zoneCtx) return;

		zoneCtx.add(() => {
			if (prefersReducedMotion()) {
				gsap.set(el, { scale: 1, opacity: 1 });
				return;
			}
			gsap.to(el, {
				scale: active ? 1.006 : 1,
				duration: 0.16,
				ease: 'power2.out',
				overwrite: 'auto'
			});
		});
	});

	let extensionsPreview = $derived(
		acceptedExtensions
			.slice(0, 8)
			.map((ext) => ext.toUpperCase())
			.join(' · ')
	);
</script>

<div
	bind:this={zoneEl}
	role="region"
	aria-label="Area seret dan lepas file"
	class="rounded-xl border border-dashed transition-colors {isDragOver
		? 'border-accent bg-accent-soft'
		: 'border-line-strong bg-surface/75 hover:border-accent/45 hover:bg-surface'} {compact
		? 'px-4 py-2.5'
		: 'px-6 py-11'}"
>
	{#if compact}
		<div class="flex items-center justify-between gap-4">
			<div class="flex min-w-0 items-center gap-3">
				<div
					class="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-accent-soft text-accent"
				>
					<Upload class="h-4 w-4" />
				</div>
				<div class="min-w-0">
					<div class="truncate text-xs font-medium text-ink">
						{isDragOver
							? 'Lepaskan file untuk masuk ke antrian'
							: `Seret & lepas file ${categoryLabel} ke sini`}
					</div>
					<div class="truncate font-mono text-[10px] text-ink-muted">{extensionsPreview}</div>
				</div>
			</div>
			<button
				type="button"
				onclick={onPickFiles}
				class="inline-flex shrink-0 items-center gap-1.5 rounded-lg border border-line-strong bg-surface px-3 py-1.5 text-xs font-medium text-ink transition-colors hover:bg-surface-subtle focus-visible:ring-2 focus-visible:ring-accent/40 focus-visible:outline-none"
			>
				<FolderOpen class="h-3.5 w-3.5 text-accent" />
				Pilih File
			</button>
		</div>
	{:else}
		<div class="flex flex-col items-center justify-center text-center">
			<div
				class="mb-3.5 flex h-11 w-11 items-center justify-center rounded-xl bg-accent-soft text-accent"
			>
				<Upload class="h-5 w-5" />
			</div>
			<h2 class="text-sm font-semibold text-ink">
				{isDragOver
					? 'Lepaskan file untuk menambahkan ke antrian'
					: `Seret & lepas file ${categoryLabel} di sini`}
			</h2>
			<p class="mt-1.5 font-mono text-[11px] text-ink-muted">{extensionsPreview}</p>
			<button
				type="button"
				onclick={onPickFiles}
				class="mt-5 inline-flex items-center gap-2 rounded-lg border border-line-strong bg-surface px-4 py-2 text-xs font-medium text-ink shadow-[0_1px_2px_rgba(31,27,23,0.05)] transition-colors hover:bg-surface-subtle focus-visible:ring-2 focus-visible:ring-accent/40 focus-visible:outline-none"
			>
				<FolderOpen class="h-3.5 w-3.5 text-accent" />
				Pilih File
				<kbd
					class="ml-0.5 rounded bg-surface-subtle px-1.5 py-0.5 font-mono text-[10px] text-ink-muted"
				>
					Ctrl+O
				</kbd>
			</button>
		</div>
	{/if}
</div>
