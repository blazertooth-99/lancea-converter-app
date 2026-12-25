<script lang="ts">
	import '../app.css';
	import type { Snippet } from 'svelte';
	import { THEME_STORAGE_KEY } from '$lib/stores/queue.svelte';

	interface Props {
		children: Snippet;
	}

	let { children }: Props = $props();

	if (typeof document !== 'undefined') {
		try {
			const stored = localStorage.getItem(THEME_STORAGE_KEY);
			const theme = stored === 'dark' || stored === 'light' ? stored : 'light';
			document.documentElement.dataset.theme = theme;
		} catch {
			document.documentElement.dataset.theme = 'light';
		}
	}
</script>

{@render children()}
