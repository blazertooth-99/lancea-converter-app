<script lang="ts">
	import { Camera, Globe, Film, FileText, Sparkles, Cpu, Layers, Settings } from 'lucide-svelte';
	import type { CategoryId, PoolStats } from '$lib/types/job';

	interface Props {
		activeCategory: CategoryId;
		poolStats: PoolStats | null;
		isDesktop: boolean;
		activeWatchCount?: number;
		onSelectCategory: (category: CategoryId) => void;
		onOpenSettings: () => void;
	}

	let {
		activeCategory,
		poolStats,
		isDesktop,
		activeWatchCount = 0,
		onSelectCategory,
		onOpenSettings
	}: Props = $props();

	const primaryItems: Array<{
		id: CategoryId;
		label: string;
		hint: string;
		shortcut: string;
		icon: typeof Camera;
	}> = [
		{ id: 'photo', label: 'Fotografi', hint: 'RAW, HEIC, AVIF', shortcut: '1', icon: Camera },
		{ id: 'web', label: 'Web', hint: 'WebP, AVIF, SVG', shortcut: '2', icon: Globe },
		{ id: 'video', label: 'Video & Audio', hint: 'MP4, MKV, MP3, GIF', shortcut: '3', icon: Film },
		{ id: 'doc', label: 'Dokumen', hint: 'PDF, MD, HTML', shortcut: '4', icon: FileText }
	];
</script>

<aside
	class="flex h-full w-60 shrink-0 flex-col justify-between border-r border-zinc-800/90 bg-zinc-950 px-3 py-4"
>
	<div class="space-y-6">
		<!-- Brand Header -->
		<div class="flex items-center gap-2.5 px-2">
			<div
				class="flex h-8 w-8 items-center justify-center rounded-md border border-zinc-700 bg-zinc-900 text-emerald-400"
			>
				<Layers class="h-4 w-4" />
			</div>
			<div class="min-w-0">
				<div class="truncate text-sm font-semibold tracking-tight text-zinc-100">
					Lancea Converter
				</div>
				<div class="text-[11px] text-zinc-500">Local Batch Engine</div>
			</div>
		</div>

		<!-- Primary 3 Categories -->
		<nav aria-label="Kategori utama" class="space-y-1">
			<div class="px-2 pb-1 text-[10px] font-medium tracking-wider text-zinc-500 uppercase">
				Kategori
			</div>
			{#each primaryItems as item}
				{@const Icon = item.icon}
				{@const isActive = activeCategory === item.id}
				<button
					type="button"
					onclick={() => onSelectCategory(item.id)}
					class="group flex w-full items-center justify-between rounded-md px-2.5 py-2 text-left transition-colors focus-visible:ring-1 focus-visible:ring-emerald-500 focus-visible:outline-none {isActive
						? 'border border-zinc-700/80 bg-zinc-900 text-zinc-100'
						: 'border border-transparent text-zinc-400 hover:bg-zinc-900/60 hover:text-zinc-200'}"
				>
					<div class="flex min-w-0 items-center gap-2.5">
						<Icon
							class="h-4 w-4 shrink-0 {isActive
								? 'text-emerald-400'
								: 'text-zinc-500 group-hover:text-zinc-300'}"
						/>
						<div class="min-w-0">
							<div class="truncate text-xs font-medium">{item.label}</div>
							<div class="truncate text-[10px] text-zinc-500">{item.hint}</div>
						</div>
					</div>
					<kbd
						class="rounded border border-zinc-800 bg-zinc-900/80 px-1.5 py-0.5 font-mono text-[10px] text-zinc-500"
					>
						{item.shortcut}
					</kbd>
				</button>
			{/each}
		</nav>

		<!-- AI Studio Tab -->
		<div class="space-y-1 border-t border-zinc-800/80 pt-4">
			<div class="px-2 pb-1 text-[10px] font-medium tracking-wider text-zinc-500 uppercase">
				Dedicated GPU Queue
			</div>
			<button
				type="button"
				onclick={() => onSelectCategory('ai')}
				class="group flex w-full items-center justify-between rounded-md px-2.5 py-2 text-left transition-colors focus-visible:ring-1 focus-visible:ring-emerald-500 focus-visible:outline-none {activeCategory ===
				'ai'
					? 'border border-emerald-500/40 bg-emerald-950/30 text-zinc-100'
					: 'border border-transparent text-zinc-400 hover:bg-zinc-900/60 hover:text-zinc-200'}"
			>
				<div class="flex min-w-0 items-center gap-2.5">
					<Sparkles
						class="h-4 w-4 shrink-0 {activeCategory === 'ai'
							? 'text-emerald-400'
							: 'text-zinc-500 group-hover:text-zinc-300'}"
					/>
					<div class="min-w-0">
						<div class="truncate text-xs font-medium">AI Studio</div>
						<div class="truncate text-[10px] text-zinc-500">Upscale, Denoise (1x GPU)</div>
					</div>
				</div>
				<kbd
					class="rounded border border-zinc-800 bg-zinc-900/80 px-1.5 py-0.5 font-mono text-[10px] text-zinc-500"
				>
					5
				</kbd>
			</button>
		</div>
	</div>

	<!-- Worker Pool Telemetry -->
	<div class="space-y-2 rounded-md border border-zinc-800/90 bg-zinc-900/50 p-2.5">
		<div class="flex items-center justify-between text-[11px] font-medium text-zinc-300">
			<span class="flex items-center gap-1.5">
				<Cpu class="h-3.5 w-3.5 text-zinc-400" />
				Worker Pools
			</span>
			<span
				class="rounded px-1.5 py-0.5 text-[10px] font-medium {isDesktop
					? 'bg-emerald-500/15 text-emerald-400'
					: 'bg-amber-500/15 text-amber-400'}"
			>
				{isDesktop ? 'Tauri IPC' : 'Preview'}
			</span>
		</div>

		<div class="grid grid-cols-2 gap-1.5 font-mono text-[11px] tabular-nums">
			<div class="rounded border border-zinc-800 bg-zinc-950/70 px-2 py-1">
				<div class="text-[9px] text-zinc-500 uppercase">CPU Pool</div>
				<div class="text-zinc-200">
					{#if poolStats}
						{poolStats.cpuActive}/{poolStats.cpuConcurrency}
					{:else}
						Auto
					{/if}
				</div>
			</div>
			<div class="rounded border border-zinc-800 bg-zinc-950/70 px-2 py-1">
				<div class="text-[9px] text-zinc-500 uppercase">GPU/AI</div>
				<div class="text-zinc-200">
					{#if poolStats}
						{poolStats.gpuAiActive}/{poolStats.gpuAiConcurrency}
					{:else}
						0/1
					{/if}
				</div>
			</div>
		</div>

		<div class="flex items-center justify-between text-[10px] text-zinc-500">
			<span>Ctrl+O Tambah</span>
			<span>Ctrl+↵ Mulai</span>
		</div>

		<button
			type="button"
			onclick={onOpenSettings}
			class="flex w-full items-center justify-between rounded border border-zinc-800 bg-zinc-950/80 px-2.5 py-1.5 text-[11px] font-medium text-zinc-300 transition-colors hover:border-zinc-700 hover:bg-zinc-900 hover:text-zinc-100 focus-visible:ring-1 focus-visible:ring-emerald-500 focus-visible:outline-none"
		>
			<span class="flex items-center gap-1.5">
				<Settings class="h-3.5 w-3.5 text-zinc-400" />
				Pengaturan & Lisensi
			</span>
			{#if activeWatchCount > 0}
				<span class="rounded bg-emerald-500/20 px-1.5 py-0.5 font-mono text-[10px] text-emerald-300">
					{activeWatchCount}W
				</span>
			{:else}
				<kbd class="font-mono text-[10px] text-zinc-500">Ctrl+,</kbd>
			{/if}
		</button>
	</div>
</aside>
