<script lang="ts">
	import { gsap } from 'gsap';
	import { X, FolderSync, Sliders, Scale } from 'lucide-svelte';
	import WatchFolderPanel from './WatchFolderPanel.svelte';
	import PresetManager from './PresetManager.svelte';
	import AboutLicensesPanel from './AboutLicensesPanel.svelte';
	import type { ConversionPreset, WatchRule, WatchRuleStatus } from '$lib/types/job';

	interface Props {
		presets: ConversionPreset[];
		watchRules: WatchRule[];
		activeWatchers: WatchRuleStatus[];
		isDesktop: boolean;
		onClose: () => void;
		onSavePreset: (preset: ConversionPreset) => Promise<void>;
		onDeletePreset: (presetId: string) => Promise<void>;
		onApplyPreset: (presetId: string) => Promise<void>;
		onImportPresets: (presets: ConversionPreset[]) => Promise<number>;
		onUpsertWatchRule: (rule: WatchRule) => Promise<void>;
		onToggleWatchRule: (ruleId: string, enabled: boolean) => Promise<void>;
		onRemoveWatchRule: (ruleId: string) => Promise<void>;
	}

	let {
		presets,
		watchRules,
		activeWatchers,
		isDesktop,
		onClose,
		onSavePreset,
		onDeletePreset,
		onApplyPreset,
		onImportPresets,
		onUpsertWatchRule,
		onToggleWatchRule,
		onRemoveWatchRule
	}: Props = $props();

	let activeTab = $state<'watch' | 'presets' | 'about'>('watch');
	let dialogEl: HTMLDivElement | undefined = $state();

	$effect(() => {
		if (!dialogEl) return;
		const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
		const ctx = gsap.context(() => {
			if (reduced) return;
			gsap.from(dialogEl!, {
				y: 8,
				scale: 0.985,
				opacity: 0,
				duration: 0.18,
				ease: 'power2.out',
				clearProps: 'transform,opacity'
			});
		}, dialogEl);
		return () => ctx.revert();
	});
</script>

<div
	role="dialog"
	aria-modal="true"
	aria-label="Pengaturan, Watch Folder, Preset & Lisensi"
	class="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
>
	<div
		bind:this={dialogEl}
		class="flex max-h-[88vh] w-full max-w-3xl flex-col overflow-hidden rounded-lg border border-zinc-800 bg-zinc-950 shadow-2xl"
	>
		<!-- Modal Header + Tabs -->
		<div class="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 px-4 py-3">
			<div class="flex items-center gap-1.5">
				<button
					type="button"
					onclick={() => (activeTab = 'watch')}
					class="inline-flex items-center gap-1.5 rounded px-2.5 py-1.5 text-xs font-medium transition-colors {activeTab ===
					'watch'
						? 'border border-zinc-700 bg-zinc-900 text-emerald-300'
						: 'text-zinc-400 hover:bg-zinc-900/60 hover:text-zinc-200'}"
				>
					<FolderSync class="h-3.5 w-3.5" />
					Watch Folder
				</button>
				<button
					type="button"
					onclick={() => (activeTab = 'presets')}
					class="inline-flex items-center gap-1.5 rounded px-2.5 py-1.5 text-xs font-medium transition-colors {activeTab ===
					'presets'
						? 'border border-zinc-700 bg-zinc-900 text-emerald-300'
						: 'text-zinc-400 hover:bg-zinc-900/60 hover:text-zinc-200'}"
				>
					<Sliders class="h-3.5 w-3.5" />
					Preset Manager
				</button>
				<button
					type="button"
					onclick={() => (activeTab = 'about')}
					class="inline-flex items-center gap-1.5 rounded px-2.5 py-1.5 text-xs font-medium transition-colors {activeTab ===
					'about'
						? 'border border-zinc-700 bg-zinc-900 text-emerald-300'
						: 'text-zinc-400 hover:bg-zinc-900/60 hover:text-zinc-200'}"
				>
					<Scale class="h-3.5 w-3.5" />
					Tentang & Lisensi
				</button>
			</div>

			<button
				type="button"
				onclick={onClose}
				aria-label="Tutup pengaturan"
				class="rounded border border-zinc-800 bg-zinc-900 p-1 text-zinc-400 hover:text-zinc-100"
			>
				<X class="h-4 w-4" />
			</button>
		</div>

		<!-- Modal Body -->
		<div class="min-h-0 flex-1 overflow-y-auto p-4">
			{#if activeTab === 'watch'}
				<WatchFolderPanel
					{presets}
					{watchRules}
					{activeWatchers}
					{isDesktop}
					onUpsertRule={onUpsertWatchRule}
					onToggleRule={onToggleWatchRule}
					onRemoveRule={onRemoveWatchRule}
				/>
			{:else if activeTab === 'presets'}
				<PresetManager
					{presets}
					{onSavePreset}
					{onDeletePreset}
					onApplyPreset={async (id) => {
						await onApplyPreset(id);
						onClose();
					}}
					{onImportPresets}
				/>
			{:else}
				<AboutLicensesPanel />
			{/if}
		</div>
	</div>
</div>
