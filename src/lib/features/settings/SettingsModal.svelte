<script lang="ts">
	import { gsap } from 'gsap';
	import { X, FolderSync, Sliders, Scale } from 'lucide-svelte';
	import { animateEnter } from '$lib/utils/motion';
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
		const ctx = gsap.context(() => {
			animateEnter(dialogEl!, { y: 8, scale: 0.985, duration: 0.2 });
		}, dialogEl);
		return () => ctx.revert();
	});
</script>

<div
	role="dialog"
	aria-modal="true"
	aria-label="Pengaturan, Watch Folder, Preset & Lisensi"
	style="background-color: var(--modal-scrim);"
	class="fixed inset-0 z-50 flex items-center justify-center p-4"
>
	<div
		bind:this={dialogEl}
		style="box-shadow: var(--shadow-modal);"
		class="flex max-h-[88vh] w-full max-w-3xl flex-col overflow-hidden rounded-xl border border-line bg-surface"
	>
		<!-- Modal Header + Tabs -->
		<div
			class="flex flex-wrap items-center justify-between gap-2 border-b border-line bg-sidebar/70 px-4 py-3"
		>
			<div class="flex items-center gap-1 rounded-lg border border-line bg-canvas p-0.5">
				<button
					type="button"
					onclick={() => (activeTab = 'watch')}
					class="inline-flex items-center gap-1.5 rounded-md px-2.5 py-1.5 text-xs font-medium transition-colors {activeTab ===
					'watch'
						? 'bg-surface text-accent shadow-2xs'
						: 'text-ink-muted hover:text-ink'}"
				>
					<FolderSync class="h-3.5 w-3.5" />
					Watch Folder
				</button>
				<button
					type="button"
					onclick={() => (activeTab = 'presets')}
					class="inline-flex items-center gap-1.5 rounded-md px-2.5 py-1.5 text-xs font-medium transition-colors {activeTab ===
					'presets'
						? 'bg-surface text-accent shadow-2xs'
						: 'text-ink-muted hover:text-ink'}"
				>
					<Sliders class="h-3.5 w-3.5" />
					Preset Manager
				</button>
				<button
					type="button"
					onclick={() => (activeTab = 'about')}
					class="inline-flex items-center gap-1.5 rounded-md px-2.5 py-1.5 text-xs font-medium transition-colors {activeTab ===
					'about'
						? 'bg-surface text-accent shadow-2xs'
						: 'text-ink-muted hover:text-ink'}"
				>
					<Scale class="h-3.5 w-3.5" />
					Tentang & Lisensi
				</button>
			</div>

			<button
				type="button"
				onclick={onClose}
				aria-label="Tutup pengaturan"
				class="rounded-md border border-line bg-surface p-1.5 text-ink-muted transition-colors hover:border-line-strong hover:text-ink focus-visible:ring-2 focus-visible:ring-accent/40 focus-visible:outline-none"
			>
				<X class="h-4 w-4" />
			</button>
		</div>

		<!-- Modal Body -->
		<div class="min-h-0 flex-1 overflow-y-auto p-5">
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
