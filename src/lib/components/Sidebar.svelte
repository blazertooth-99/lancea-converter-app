<script lang="ts">
	import { gsap } from 'gsap';
	import {
		Camera,
		Globe,
		Film,
		FileText,
		Sparkles,
		Layers,
		Settings,
		Sun,
		Moon
	} from 'lucide-svelte';
	import { animateSlideIndicator } from '$lib/utils/motion';
	import type { CategoryId, PoolStats, ThemeMode } from '$lib/types/job';

	interface Props {
		activeCategory: CategoryId;
		poolStats: PoolStats | null;
		isDesktop: boolean;
		isHydrated?: boolean;
		theme?: ThemeMode;
		activeWatchCount?: number;
		onSelectCategory: (category: CategoryId) => void;
		onToggleTheme?: () => void;
		onOpenSettings: () => void;
	}

	let {
		activeCategory,
		poolStats,
		isDesktop,
		isHydrated = true,
		theme = 'light',
		activeWatchCount = 0,
		onSelectCategory,
		onToggleTheme = () => {},
		onOpenSettings
	}: Props = $props();

	const primaryItems: Array<{
		id: CategoryId;
		label: string;
		shortcut: string;
		icon: typeof Camera;
	}> = [
		{ id: 'photo', label: 'Fotografi', shortcut: '1', icon: Camera },
		{ id: 'web', label: 'Web', shortcut: '2', icon: Globe },
		{ id: 'video', label: 'Video & Audio', shortcut: '3', icon: Film },
		{ id: 'doc', label: 'Dokumen', shortcut: '4', icon: FileText }
	];

	let navContainerEl: HTMLElement | undefined = $state();
	let indicatorEl: HTMLSpanElement | undefined = $state();
	let buttonEls: Partial<Record<CategoryId, HTMLButtonElement>> = {};
	let navCtx: gsap.Context | null = null;
	let hasHydratedPosition = false;

	function bindNavButton(node: HTMLButtonElement, id: CategoryId) {
		buttonEls[id] = node;
		return {
			destroy() {
				if (buttonEls[id] === node) {
					delete buttonEls[id];
				}
			}
		};
	}

	// Persistent GSAP context tied to nav mount/unmount so indicator glides from live y position
	$effect(() => {
		const container = navContainerEl;
		if (!container) return;

		const ctx = gsap.context(() => {}, container);
		navCtx = ctx;

		const handleResize = () => {
			const indicator = indicatorEl;
			const target = buttonEls[activeCategory];
			if (indicator && target) {
				ctx.add(() => animateSlideIndicator(indicator, target, true));
			}
		};
		window.addEventListener('resize', handleResize);

		return () => {
			window.removeEventListener('resize', handleResize);
			ctx.revert();
			if (navCtx === ctx) navCtx = null;
		};
	});

	$effect(() => {
		const current = activeCategory;
		const hydrated = isHydrated;
		const indicator = indicatorEl;
		const target = buttonEls[current];
		if (!navCtx || !indicator || !target) return;

		const immediate = !hydrated || !hasHydratedPosition;
		if (hydrated) {
			hasHydratedPosition = true;
		}

		navCtx.add(() => {
			animateSlideIndicator(indicator, target, immediate);
		});
	});

	let poolSummary = $derived(
		poolStats
			? `CPU ${poolStats.cpuActive}/${poolStats.cpuConcurrency} · GPU ${poolStats.gpuAiActive}/${poolStats.gpuAiConcurrency}`
			: 'Auto · 0/1'
	);
</script>

<aside
	class="flex h-full w-56 shrink-0 flex-col justify-between border-r border-line bg-sidebar px-3 py-4 select-none"
>
	<div class="space-y-6">
		<!-- Brand Header -->
		<div class="flex items-center gap-2.5 px-2">
			<div
				class="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-accent/15 bg-accent-soft text-accent"
			>
				<Layers class="h-4 w-4" />
			</div>
			<div class="min-w-0">
				<div class="truncate text-sm font-semibold tracking-tight text-ink">Lancea</div>
				<div class="text-[11px] text-ink-muted">Konverter Lokal</div>
			</div>
		</div>

		<!-- Navigation with Sliding Active Rail -->
		<nav bind:this={navContainerEl} aria-label="Kategori konversi" class="relative space-y-0.5">
			<span
				bind:this={indicatorEl}
				aria-hidden="true"
				class="pointer-events-none absolute top-0 left-0 h-[18px] w-[3px] rounded-full bg-accent opacity-0"
			></span>

			<div class="px-2.5 pb-1.5 text-[10px] font-medium tracking-wider text-ink-muted uppercase">
				Workspace
			</div>

			{#each primaryItems as item}
				{@const Icon = item.icon}
				{@const isActive = activeCategory === item.id}
				<button
					type="button"
					use:bindNavButton={item.id}
					onclick={() => onSelectCategory(item.id)}
					aria-current={isActive ? 'page' : undefined}
					class="group flex w-full items-center justify-between rounded-lg py-2 pr-2.5 pl-3 text-left text-[13px] transition-colors focus-visible:ring-2 focus-visible:ring-accent/40 focus-visible:outline-none {isActive
						? 'bg-surface font-medium text-ink shadow-[0_1px_2px_rgba(31,27,23,0.06)]'
						: 'text-ink-secondary hover:bg-surface-subtle/75 hover:text-ink'}"
				>
					<span class="flex min-w-0 items-center gap-2.5">
						<Icon
							class="h-4 w-4 shrink-0 transition-colors {isActive
								? 'text-accent'
								: 'text-ink-muted group-hover:text-ink-secondary'}"
						/>
						<span class="truncate">{item.label}</span>
					</span>
					<kbd
						class="rounded px-1.5 py-0.5 font-mono text-[10px] {isActive
							? 'bg-surface-subtle text-ink-secondary'
							: 'text-ink-muted'}"
					>
						{item.shortcut}
					</kbd>
				</button>
			{/each}

			<div class="my-2.5 border-t border-line"></div>

			<button
				type="button"
				use:bindNavButton={'ai'}
				onclick={() => onSelectCategory('ai')}
				aria-current={activeCategory === 'ai' ? 'page' : undefined}
				class="group flex w-full items-center justify-between rounded-lg py-2 pr-2.5 pl-3 text-left text-[13px] transition-colors focus-visible:ring-2 focus-visible:ring-accent/40 focus-visible:outline-none {activeCategory ===
				'ai'
					? 'bg-surface font-medium text-ink shadow-[0_1px_2px_rgba(31,27,23,0.06)]'
					: 'text-ink-secondary hover:bg-surface-subtle/75 hover:text-ink'}"
			>
				<span class="flex min-w-0 items-center gap-2.5">
					<Sparkles
						class="h-4 w-4 shrink-0 transition-colors {activeCategory === 'ai'
							? 'text-accent'
							: 'text-ink-muted group-hover:text-ink-secondary'}"
					/>
					<span class="truncate">AI Studio</span>
				</span>
				<kbd
					class="rounded px-1.5 py-0.5 font-mono text-[10px] {activeCategory === 'ai'
						? 'bg-surface-subtle text-ink-secondary'
						: 'text-ink-muted'}"
				>
					5
				</kbd>
			</button>
		</nav>
	</div>

	<!-- Quiet Footer: Status + Settings + Theme Toggle -->
	<div class="space-y-2 border-t border-line pt-3">
		<div
			class="flex items-center justify-between gap-2 px-1.5 text-[11px] text-ink-muted"
			title="Status mesin konversi lokal ({poolSummary})"
		>
			<span class="inline-flex items-center gap-1.5 font-medium text-ink-secondary">
				<span
					class="h-1.5 w-1.5 rounded-full {isDesktop ? 'bg-success' : 'bg-warn'}"
					aria-hidden="true"
				></span>
				{isDesktop ? 'Siap' : 'Preview'}
			</span>
			<span class="truncate font-mono text-[10px] tabular-nums">{poolSummary}</span>
		</div>

		<div class="flex items-center gap-1.5">
			<button
				type="button"
				onclick={onOpenSettings}
				class="flex min-w-0 flex-1 items-center justify-between rounded-lg border border-line bg-surface/85 px-2.5 py-1.5 text-xs font-medium text-ink-secondary transition-colors hover:border-line-strong hover:bg-surface hover:text-ink focus-visible:ring-2 focus-visible:ring-accent/40 focus-visible:outline-none"
			>
				<span class="flex min-w-0 items-center gap-1.5">
					<Settings class="h-3.5 w-3.5 shrink-0 text-ink-muted" />
					<span class="truncate">Pengaturan</span>
				</span>
				{#if activeWatchCount > 0}
					<span
						class="shrink-0 rounded-full bg-success-soft px-1.5 py-0.5 font-mono text-[10px] text-success tabular-nums"
					>
						{activeWatchCount}W
					</span>
				{/if}
			</button>

			<button
				type="button"
				onclick={onToggleTheme}
				aria-label={theme === 'dark' ? 'Beralih ke tema terang' : 'Beralih ke tema gelap'}
				title={theme === 'dark' ? 'Tema Terang (Warm Linen)' : 'Tema Gelap (Warm Espresso)'}
				class="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-line bg-surface/85 text-ink-secondary transition-colors hover:border-line-strong hover:bg-surface hover:text-ink focus-visible:ring-2 focus-visible:ring-accent/40 focus-visible:outline-none"
			>
				{#if theme === 'dark'}
					<Sun class="h-3.5 w-3.5" />
				{:else}
					<Moon class="h-3.5 w-3.5" />
				{/if}
			</button>
		</div>
	</div>
</aside>
