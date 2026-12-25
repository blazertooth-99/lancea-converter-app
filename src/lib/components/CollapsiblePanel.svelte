<script lang="ts">
	import type { Snippet } from 'svelte';
	import { gsap } from 'gsap';
	import { ChevronRight } from 'lucide-svelte';
	import { animateEnter, animateRotate } from '$lib/utils/motion';

	interface Props {
		title: string;
		summary: string;
		expanded?: boolean;
		badge?: string;
		headerAction?: Snippet;
		children: Snippet;
	}

	let {
		title,
		summary,
		expanded = $bindable(false),
		badge,
		headerAction,
		children
	}: Props = $props();

	let chevronEl: HTMLSpanElement | undefined = $state();
	let bodyEl: HTMLDivElement | undefined = $state();
	let hasMounted = false;

	$effect(() => {
		const isOpen = expanded;
		const chevron = chevronEl;
		const body = bodyEl;
		const immediate = !hasMounted;
		hasMounted = true;

		const scope = body?.parentElement ?? chevron?.parentElement;
		if (!scope) return;

		const ctx = gsap.context(() => {
			if (chevron) {
				animateRotate(chevron, isOpen ? 90 : 0, immediate);
			}
			if (isOpen && body && !immediate) {
				animateEnter(body, { y: -4, duration: 0.18, fromOpacity: 0 });
			}
		}, scope);

		return () => ctx.revert();
	});
</script>

<section class="rounded-xl border border-line bg-surface">
	<div class="flex items-center justify-between gap-3 px-4 py-2.5">
		<button
			type="button"
			aria-expanded={expanded}
			onclick={() => (expanded = !expanded)}
			class="group flex min-w-0 flex-1 items-center gap-2.5 rounded-md py-0.5 text-left transition-colors focus-visible:ring-2 focus-visible:ring-accent/40 focus-visible:outline-none"
		>
			<span
				bind:this={chevronEl}
				class="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded text-ink-muted transition-colors group-hover:text-ink"
			>
				<ChevronRight class="h-3.5 w-3.5" />
			</span>

			<div class="flex min-w-0 flex-1 items-center gap-2">
				<span class="shrink-0 text-xs font-semibold text-ink">{title}</span>
				{#if summary}
					<span class="text-line-strong" aria-hidden="true">·</span>
					<span class="truncate text-xs text-ink-muted">{summary}</span>
				{/if}
			</div>

			{#if badge}
				<span
					class="shrink-0 rounded-full bg-surface-subtle px-2 py-0.5 text-[10px] font-medium text-ink-secondary"
				>
					{badge}
				</span>
			{/if}
		</button>

		{#if headerAction}
			<div class="shrink-0">
				{@render headerAction()}
			</div>
		{/if}
	</div>

	<div bind:this={bodyEl} class:hidden={!expanded} class="border-t border-line px-4 py-3.5">
		{@render children()}
	</div>
</section>
