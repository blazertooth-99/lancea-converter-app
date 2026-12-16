<script lang="ts">
	import { PDFViewer } from '@embedpdf/viewer-svelte';
	import { X, ShieldCheck, Lock, FileText, FolderOpen } from 'lucide-svelte';
	import {
		EMBEDPDF_OFFLINE_ENGINE,
		EMBEDPDF_OFFLINE_FEATURES
	} from './offline-config';

	interface Props {
		src: string | null;
		fileName: string;
		onPickAnotherPdf: () => void;
		onClose: () => void;
	}

	let { src, fileName, onPickAnotherPdf, onClose }: Props = $props();
</script>

<div
	class="fixed inset-0 z-50 flex flex-col bg-zinc-950/95"
	role="dialog"
	aria-modal="true"
	aria-label="Offline Interactive PDF Editor"
>
	<!-- Crisp Desktop Utility Header -->
	<header
		class="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-950 px-4 py-2.5 text-xs"
	>
		<div class="flex min-w-0 items-center gap-2.5">
			<FileText class="h-4 w-4 shrink-0 text-emerald-400" />
			<span class="truncate font-medium text-zinc-100">{fileName || 'Editor PDF Offline'}</span>
			<span
				class="inline-flex items-center gap-1 rounded border border-emerald-500/35 bg-emerald-950/40 px-2 py-0.5 font-mono text-[10px] text-emerald-300"
			>
				<ShieldCheck class="h-3 w-3" />
				100% Offline WASM · Local /fonts/
			</span>
			<span
				class="inline-flex items-center gap-1 rounded border border-zinc-800 bg-zinc-900 px-2 py-0.5 font-mono text-[10px] text-zinc-400"
			>
				<Lock class="h-3 w-3 text-zinc-500" />
				Incremental Save (Redaction Rewrite Ready)
			</span>
		</div>

		<div class="flex items-center gap-2">
			<button
				type="button"
				onclick={onPickAnotherPdf}
				class="inline-flex items-center gap-1.5 rounded border border-zinc-700 bg-zinc-900 px-2.5 py-1 text-[11px] font-medium text-zinc-200 hover:bg-zinc-800"
			>
				<FolderOpen class="h-3.5 w-3.5 text-emerald-400" />
				Buka PDF Lain
			</button>
			<button
				type="button"
				onclick={onClose}
				aria-label="Tutup Editor PDF"
				class="inline-flex items-center gap-1 rounded border border-zinc-700 bg-zinc-900 px-2.5 py-1 text-[11px] font-medium text-zinc-200 hover:border-red-500/50 hover:text-red-300"
			>
				<X class="h-3.5 w-3.5" />
				Tutup
			</button>
		</div>
	</header>

	<!-- Interactive @embedpdf/viewer-svelte Canvas -->
	<div class="relative min-h-0 flex-1 bg-zinc-900">
		{#if src}
			<PDFViewer
				{src}
				features={EMBEDPDF_OFFLINE_FEATURES}
				engine={EMBEDPDF_OFFLINE_ENGINE}
				theme={{ preference: 'dark' }}
				style="height: 100%; width: 100%;"
			/>
		{:else}
			<div class="flex h-full flex-col items-center justify-center gap-3 text-zinc-400">
				<FileText class="h-8 w-8 text-zinc-600" />
				<p class="text-xs">Pilih file PDF lokal untuk mulai mengedit secara offline.</p>
				<button
					type="button"
					onclick={onPickAnotherPdf}
					class="rounded-md border border-emerald-500/40 bg-emerald-600 px-3 py-1.5 text-xs font-medium text-zinc-950 hover:bg-emerald-500"
				>
					Pilih File PDF
				</button>
			</div>
		{/if}
	</div>
</div>
