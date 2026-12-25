<script lang="ts">
	import { gsap } from 'gsap';
	import { PDFViewer } from '@embedpdf/viewer-svelte';
	import { X, ShieldCheck, FileText, FolderOpen } from 'lucide-svelte';
	import { animateEnter } from '$lib/utils/motion';
	import type { ThemeMode } from '$lib/types/job';
	import {
		EMBEDPDF_OFFLINE_ENGINE,
		EMBEDPDF_OFFLINE_FEATURES
	} from './offline-config';

	interface Props {
		src: string | null;
		fileName: string;
		theme?: ThemeMode;
		onPickAnotherPdf: () => void;
		onClose: () => void;
	}

	let { src, fileName, theme = 'light', onPickAnotherPdf, onClose }: Props = $props();

	let shellEl: HTMLDivElement | undefined = $state();

	$effect(() => {
		if (!shellEl) return;
		const ctx = gsap.context(() => {
			animateEnter(shellEl!, { y: 6, duration: 0.2 });
		}, shellEl);
		return () => ctx.revert();
	});
</script>

<div
	bind:this={shellEl}
	class="fixed inset-0 z-50 flex flex-col bg-canvas"
	role="dialog"
	aria-modal="true"
	aria-label="Editor PDF Offline"
>
	<!-- Warm Utility Header -->
	<header
		class="flex flex-wrap items-center justify-between gap-2 border-b border-line bg-sidebar px-4 py-2.5 text-xs"
	>
		<div class="flex min-w-0 items-center gap-2.5">
			<FileText class="h-4 w-4 shrink-0 text-accent" />
			<span class="truncate font-semibold text-ink">{fileName || 'Editor PDF Offline'}</span>
			<span
				class="inline-flex items-center gap-1 rounded-full bg-success-soft px-2 py-0.5 text-[10px] font-medium text-success"
			>
				<ShieldCheck class="h-3 w-3" />
				100% Offline
			</span>
		</div>

		<div class="flex items-center gap-2">
			<button
				type="button"
				onclick={onPickAnotherPdf}
				class="inline-flex items-center gap-1.5 rounded-lg border border-line-strong bg-surface px-2.5 py-1 text-[11px] font-medium text-ink transition-colors hover:bg-surface-subtle focus-visible:ring-2 focus-visible:ring-accent/40 focus-visible:outline-none"
			>
				<FolderOpen class="h-3.5 w-3.5 text-accent" />
				Buka PDF Lain
			</button>
			<button
				type="button"
				onclick={onClose}
				aria-label="Tutup Editor PDF"
				class="inline-flex items-center gap-1 rounded-lg border border-line-strong bg-surface px-2.5 py-1 text-[11px] font-medium text-ink-secondary transition-colors hover:border-danger/40 hover:bg-danger-soft hover:text-danger focus-visible:ring-2 focus-visible:ring-danger/40 focus-visible:outline-none"
			>
				<X class="h-3.5 w-3.5" />
				Tutup
			</button>
		</div>
	</header>

	<!-- Interactive @embedpdf/viewer-svelte Canvas -->
	<div class="relative min-h-0 flex-1 bg-canvas">
		{#if src}
			<PDFViewer
				{src}
				features={EMBEDPDF_OFFLINE_FEATURES}
				engine={EMBEDPDF_OFFLINE_ENGINE}
				theme={{ preference: theme }}
				style="height: 100%; width: 100%;"
			/>
		{:else}
			<div class="flex h-full flex-col items-center justify-center gap-3 text-ink-muted">
				<FileText class="h-8 w-8 text-line-strong" />
				<p class="text-xs">Pilih file PDF lokal untuk mulai mengedit secara offline.</p>
				<button
					type="button"
					onclick={onPickAnotherPdf}
					class="rounded-lg bg-accent px-3.5 py-1.5 text-xs font-medium text-accent-ink transition-colors hover:bg-accent-hover"
				>
					Pilih File PDF
				</button>
			</div>
		{/if}
	</div>
</div>
