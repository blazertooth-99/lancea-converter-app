<script lang="ts">
	import { gsap } from 'gsap';
	import { Upload, FolderOpen } from 'lucide-svelte';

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

	$effect(() => {
		if (!zoneEl) return;
		const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
		const ctx = gsap.context(() => {
			if (reduced) {
				gsap.set(zoneEl!, { scale: 1, opacity: 1 });
				return;
			}
			gsap.to(zoneEl!, {
				scale: isDragOver ? 1.008 : 1,
				duration: 0.16,
				ease: 'power2.out',
				overwrite: 'auto'
			});
		}, zoneEl);

		return () => ctx.revert();
	});

	let extensionsPreview = $derived(
		acceptedExtensions
			.slice(0, 7)
			.map((ext) => ext.toUpperCase())
			.join(' · ')
	);
</script>

<div
	bind:this={zoneEl}
	role="region"
	aria-label="Area drag and drop file"
	class="rounded-lg border border-dashed transition-colors {isDragOver
		? 'border-emerald-400 bg-emerald-950/20'
		: 'border-zinc-700/80 bg-zinc-900/40 hover:border-zinc-600'} {compact ? 'px-4 py-3' : 'px-6 py-10'}"
>
	{#if compact}
		<div class="flex items-center justify-between gap-4">
			<div class="flex items-center gap-3">
				<div
					class="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-zinc-800 bg-zinc-900 text-zinc-300"
				>
					<Upload class="h-4 w-4" />
				</div>
				<div>
					<div class="text-xs font-medium text-zinc-200">
						{isDragOver
							? 'Lepaskan file untuk masuk ke antrian batch'
							: `Seret & lepas file ${categoryLabel} ke sini`}
					</div>
					<div class="font-mono text-[10px] text-zinc-500">{extensionsPreview}</div>
				</div>
			</div>
			<button
				type="button"
				onclick={onPickFiles}
				class="inline-flex shrink-0 items-center gap-1.5 rounded-md border border-zinc-700 bg-zinc-800 px-3 py-1.5 text-xs font-medium text-zinc-100 transition-colors hover:bg-zinc-700 focus-visible:ring-1 focus-visible:ring-emerald-500 focus-visible:outline-none"
			>
				<FolderOpen class="h-3.5 w-3.5" />
				Pilih File
			</button>
		</div>
	{:else}
		<div class="flex flex-col items-center justify-center text-center">
			<div
				class="mb-3 flex h-11 w-11 items-center justify-center rounded-lg border border-zinc-800 bg-zinc-900 text-emerald-400"
			>
				<Upload class="h-5 w-5" />
			</div>
			<h2 class="text-sm font-medium text-zinc-100">
				{isDragOver
					? 'Lepaskan file sekarang untuk menambahkan ke batch queue'
					: `Seret & lepas file ${categoryLabel} di sini`}
			</h2>
			<p class="mt-1 max-w-md text-xs text-zinc-400">
				Path-only IPC — file dibaca langsung oleh Rust worker pool tanpa membebani memori browser.
			</p>
			<div class="mt-3 font-mono text-[11px] text-zinc-500">{extensionsPreview}</div>
			<button
				type="button"
				onclick={onPickFiles}
				class="mt-4 inline-flex items-center gap-2 rounded-md border border-zinc-700 bg-zinc-800 px-3.5 py-2 text-xs font-medium text-zinc-100 transition-colors hover:bg-zinc-700 focus-visible:ring-1 focus-visible:ring-emerald-500 focus-visible:outline-none"
			>
				<FolderOpen class="h-3.5 w-3.5" />
				Pilih File dari Disk
				<kbd class="ml-1 rounded bg-zinc-900 px-1.5 py-0.5 font-mono text-[10px] text-zinc-400">
					Ctrl+O
				</kbd>
			</button>
		</div>
	{/if}
</div>
