<script lang="ts">
	import { onMount } from 'svelte';
	import { gsap } from 'gsap';
	import { getCurrentWebview } from '@tauri-apps/api/webview';
	import { listen } from '@tauri-apps/api/event';
	import { Play, Square, Plus, SlidersHorizontal, Info } from 'lucide-svelte';
	import Sidebar from '$lib/components/Sidebar.svelte';
	import DropZone from '$lib/components/DropZone.svelte';
	import QueueItemRow from '$lib/components/QueueItemRow.svelte';
	import SavingsBar from '$lib/components/SavingsBar.svelte';
	import BeforeAfterSlider from '$lib/components/BeforeAfterSlider.svelte';
	import WebToolsPanel from '$lib/features/web/WebToolsPanel.svelte';
	import PhotoToolsPanel from '$lib/features/photo/PhotoToolsPanel.svelte';
	import VideoToolsPanel from '$lib/features/video/VideoToolsPanel.svelte';
	import AiStudioPanel from '$lib/features/ai/AiStudioPanel.svelte';
	import DocPdfPanel from '$lib/features/doc/pdf-editor/DocPdfPanel.svelte';
	import OfflinePdfEditor from '$lib/features/doc/pdf-editor/OfflinePdfEditor.svelte';
	import DocToolsPanel from '$lib/features/doc/DocToolsPanel.svelte';
	import SettingsModal from '$lib/features/settings/SettingsModal.svelte';
	import { queueStore } from '$lib/stores/queue.svelte';
	import { buildPreviewUrl, isDesktopRuntime, pickInputFiles } from '$lib/ipc/converter';
	import type {
		BatchQueueItem,
		CategoryId,
		CompressionMode,
		WatchFolderFileEvent
	} from '$lib/types/job';

	let isDragOver = $state(false);
	let workspaceEl: HTMLElement | undefined = $state();
	let comparingItem = $state<BatchQueueItem | null>(null);
	let editingPdfPath = $state<string | null>(null);
	let showSettings = $state(false);

	let currentModeKind = $derived(queueStore.preferences.defaultCompressionMode.mode);
	let qualityValue = $derived(
		queueStore.preferences.defaultCompressionMode.mode === 'visuallyLossless'
			? queueStore.preferences.defaultCompressionMode.quality
			: 84
	);
	let targetSizeKb = $derived(
		queueStore.preferences.defaultCompressionMode.mode === 'targetSize'
			? Math.max(10, Math.round(queueStore.preferences.defaultCompressionMode.targetBytes / 1024))
			: 100
	);
	let targetSizeMb = $derived(
		queueStore.preferences.defaultCompressionMode.mode === 'targetSize'
			? Math.max(1, Math.round(queueStore.preferences.defaultCompressionMode.targetBytes / (1024 * 1024)))
			: 25
	);

	let hasActiveJobs = $derived(queueStore.runningCount > 0);
	let canStartBatch = $derived(queueStore.queuedCount > 0);

	// Subtle category transition animation (transform + opacity only, with prefers-reduced-motion & cleanup)
	$effect(() => {
		const _cat = queueStore.activeCategory;
		if (!workspaceEl) return;
		const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
		const ctx = gsap.context(() => {
			if (reduced) return;
			gsap.fromTo(
				workspaceEl!,
				{ y: 5, opacity: 0.72 },
				{ y: 0, opacity: 1, duration: 0.18, ease: 'power2.out', clearProps: 'transform,opacity' }
			);
		}, workspaceEl);

		return () => ctx.revert();
	});

	onMount(() => {
		void queueStore.init();

		let unlistenDragDrop: (() => void) | null = null;
		let unlistenWatch: (() => void) | null = null;
		if (isDesktopRuntime()) {
			void getCurrentWebview()
				.onDragDropEvent((event) => {
					if (event.payload.type === 'enter' || event.payload.type === 'over') {
						isDragOver = true;
					} else if (event.payload.type === 'leave') {
						isDragOver = false;
					} else if (event.payload.type === 'drop') {
						isDragOver = false;
						void queueStore.enqueuePaths(event.payload.paths);
					}
				})
				.then((unlisten) => {
					unlistenDragDrop = unlisten;
				})
				.catch((err) => {
					console.error('[drag-drop] Failed to bind Tauri webview listener:', err);
				});

			void listen<WatchFolderFileEvent>('watch-folder-file', (event) => {
				void queueStore.enqueueWatchedFile(event.payload);
			})
				.then((unlisten) => {
					unlistenWatch = unlisten;
				})
				.catch((err) => {
					console.error('[watch-folder] Failed to listen for watch-folder-file:', err);
				});
		}

		const handleKeyDown = (event: KeyboardEvent) => {
			const target = event.target as HTMLElement | null;
			const isEditable =
				target?.tagName === 'INPUT' ||
				target?.tagName === 'TEXTAREA' ||
				target?.tagName === 'SELECT' ||
				target?.isContentEditable;

			if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'o') {
				event.preventDefault();
				void queueStore.pickAndEnqueueFiles();
				return;
			}

			if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
				event.preventDefault();
				void queueStore.startAllQueued();
				return;
			}

			if ((event.ctrlKey || event.metaKey) && event.key === ',') {
				event.preventDefault();
				showSettings = !showSettings;
				return;
			}

			if (event.key === 'Escape') {
				isDragOver = false;
				if (showSettings) {
					showSettings = false;
					return;
				}
				if (editingPdfPath) {
					editingPdfPath = null;
					return;
				}
				if (comparingItem) {
					comparingItem = null;
					return;
				}
				if (queueStore.runningCount > 0) {
					void queueStore.cancelAll();
				}
				return;
			}

			if (isEditable || event.ctrlKey || event.metaKey || event.altKey) return;

			const shortcutMap: Record<string, CategoryId> = {
				'1': 'photo',
				'2': 'web',
				'3': 'video',
				'4': 'doc',
				'5': 'ai'
			};
			const matched = shortcutMap[event.key];
			if (matched) {
				event.preventDefault();
				void queueStore.setCategory(matched);
			}
		};

		window.addEventListener('keydown', handleKeyDown);

		return () => {
			window.removeEventListener('keydown', handleKeyDown);
			unlistenDragDrop?.();
			unlistenWatch?.();
		};
	});

	function handleCompressionKindChange(kind: CompressionMode['mode']): void {
		if (kind === 'lossless') {
			void queueStore.setCompressionMode({ mode: 'lossless' });
		} else if (kind === 'visuallyLossless') {
			void queueStore.setCompressionMode({ mode: 'visuallyLossless', quality: qualityValue });
		} else {
			const targetBytes =
				queueStore.activeCategory === 'video'
					? Math.max(1024 * 1024, Math.round(targetSizeMb * 1024 * 1024))
					: Math.max(10_240, Math.round(targetSizeKb * 1024));
			void queueStore.setCompressionMode({
				mode: 'targetSize',
				targetBytes
			});
		}
	}

	function handleQualityInput(event: Event): void {
		const val = Number((event.currentTarget as HTMLInputElement).value);
		if (!Number.isNaN(val)) {
			void queueStore.setCompressionMode({
				mode: 'visuallyLossless',
				quality: Math.max(50, Math.min(100, val))
			});
		}
	}

	function handleTargetKbInput(event: Event): void {
		const kb = Number((event.currentTarget as HTMLInputElement).value);
		if (!Number.isNaN(kb) && kb > 0) {
			void queueStore.setCompressionMode({
				mode: 'targetSize',
				targetBytes: Math.max(10_240, Math.round(kb * 1024))
			});
		}
	}

	function handleTargetMbInput(event: Event): void {
		const mb = Number((event.currentTarget as HTMLInputElement).value);
		if (!Number.isNaN(mb) && mb > 0) {
			void queueStore.setCompressionMode({
				mode: 'targetSize',
				targetBytes: Math.max(1024 * 1024, Math.round(mb * 1024 * 1024))
			});
		}
	}

	function handleBrowserDragOver(event: DragEvent): void {
		event.preventDefault();
		isDragOver = true;
	}

	function handleBrowserDragLeave(event: DragEvent): void {
		event.preventDefault();
		isDragOver = false;
	}

	function handleBrowserDrop(event: DragEvent): void {
		event.preventDefault();
		isDragOver = false;
		if (!isDesktopRuntime()) {
			queueStore.lastNotice =
				'Browser tidak mengekspos absolute file path demi keamanan. Jalankan via `npm run tauri dev` untuk drag-and-drop lokal.';
		}
	}
</script>

<div
	class="flex h-screen w-screen overflow-hidden bg-zinc-950 text-zinc-100"
	ondragover={handleBrowserDragOver}
	ondragleave={handleBrowserDragLeave}
	ondrop={handleBrowserDrop}
	role="application"
	aria-label="Lancea Converter Desktop Workspace"
>
	<!-- Sidebar: 3 Primary Categories + AI Studio -->
	<Sidebar
		activeCategory={queueStore.activeCategory}
		poolStats={queueStore.poolStats}
		isDesktop={queueStore.isDesktop}
		activeWatchCount={queueStore.activeWatchers.length}
		onSelectCategory={(cat) => void queueStore.setCategory(cat)}
		onOpenSettings={() => (showSettings = true)}
	/>

	<!-- Main Workspace Shell -->
	<div class="flex min-w-0 flex-1 flex-col bg-zinc-950">
		<!-- Top Header & Conversion Controls -->
		<header class="border-b border-zinc-800/90 bg-zinc-950 px-5 py-3.5">
			<div class="flex flex-wrap items-center justify-between gap-3">
				<div class="min-w-0">
					<div class="flex items-center gap-2">
						<h1 class="text-sm font-semibold tracking-tight text-zinc-100">
							{queueStore.activeFeature.label}
						</h1>
						<span
							class="rounded border border-zinc-800 bg-zinc-900 px-1.5 py-0.5 font-mono text-[10px] text-zinc-400"
						>
							{queueStore.activeFeature.pool === 'gpu_ai' ? 'gpu_ai_pool (1x)' : 'cpu_pool (auto)'}
						</span>
					</div>
					<p class="mt-0.5 truncate text-xs text-zinc-500">
						{queueStore.activeFeature.shortDescription}
					</p>
				</div>

				<!-- Primary Action Buttons -->
				<div class="flex items-center gap-2">
					<button
						type="button"
						onclick={() => void queueStore.pickAndEnqueueFiles()}
						class="inline-flex items-center gap-1.5 rounded-md border border-zinc-700 bg-zinc-900 px-3 py-1.5 text-xs font-medium text-zinc-200 transition-colors hover:bg-zinc-800 focus-visible:ring-1 focus-visible:ring-emerald-500 focus-visible:outline-none"
					>
						<Plus class="h-3.5 w-3.5" />
						Tambah File
					</button>

					{#if hasActiveJobs}
						<button
							type="button"
							onclick={() => void queueStore.cancelAll()}
							class="inline-flex items-center gap-1.5 rounded-md border border-red-500/40 bg-red-950/50 px-3 py-1.5 text-xs font-medium text-red-200 transition-colors hover:bg-red-900/60 focus-visible:ring-1 focus-visible:ring-red-500 focus-visible:outline-none"
						>
							<Square class="h-3 w-3 fill-current" />
							Batal Semua
						</button>
					{/if}

					<button
						type="button"
						disabled={!canStartBatch}
						onclick={() => void queueStore.startAllQueued()}
						class="inline-flex items-center gap-1.5 rounded-md border border-emerald-500/40 bg-emerald-600 px-3.5 py-1.5 text-xs font-medium text-zinc-950 transition-colors hover:bg-emerald-500 disabled:cursor-not-allowed disabled:border-zinc-800 disabled:bg-zinc-900 disabled:text-zinc-600 focus-visible:ring-1 focus-visible:ring-emerald-400 focus-visible:outline-none"
					>
						<Play class="h-3.5 w-3.5 fill-current" />
						Mulai Batch ({queueStore.queuedCount})
					</button>
				</div>
			</div>

			<!-- Output & Compression Mode Strip -->
			<div
				class="mt-3 flex flex-wrap items-center gap-3 rounded-md border border-zinc-800/90 bg-zinc-900/50 px-3 py-2 text-xs"
			>
				<div class="flex items-center gap-1.5 text-zinc-400">
					<SlidersHorizontal class="h-3.5 w-3.5" />
					<span>Output:</span>
				</div>

				<!-- Target Format -->
				<select
					aria-label="Format output"
					value={queueStore.activeTargetFormat}
					onchange={(e) => void queueStore.setTargetFormat(e.currentTarget.value)}
					class="rounded border border-zinc-700 bg-zinc-950 px-2 py-1 font-mono text-xs text-zinc-100 uppercase focus:border-emerald-500 focus:outline-none"
				>
					{#each queueStore.activeFeature.targetFormats as fmt}
						<option value={fmt}>{fmt.toUpperCase()}</option>
					{/each}
				</select>

				<div class="h-4 w-px bg-zinc-800"></div>

				<!-- Compression Mode -->
				<select
					aria-label="Mode kompresi"
					value={currentModeKind}
					onchange={(e) =>
						handleCompressionKindChange(e.currentTarget.value as CompressionMode['mode'])}
					class="rounded border border-zinc-700 bg-zinc-950 px-2 py-1 text-xs text-zinc-100 focus:border-emerald-500 focus:outline-none"
				>
					<option value="lossless">
						{queueStore.activeCategory === 'video' ? 'Remux (-c copy)' : 'Lossless'}
					</option>
					<option value="visuallyLossless">Visually Lossless</option>
					<option value="targetSize">
						{queueStore.activeCategory === 'video' ? 'Target Web (2-Pass MB)' : 'Target Size'}
					</option>
				</select>

				{#if currentModeKind === 'visuallyLossless'}
					<label class="flex items-center gap-2 text-zinc-400">
						<span>Q</span>
						<input
							type="range"
							min="50"
							max="100"
							value={qualityValue}
							oninput={handleQualityInput}
							class="h-1 w-20 accent-emerald-500"
						/>
						<span class="w-7 font-mono text-zinc-200 tabular-nums">{qualityValue}</span>
					</label>
				{:else if currentModeKind === 'targetSize'}
					{#if queueStore.activeCategory === 'video'}
						<label class="flex items-center gap-1.5 text-zinc-400">
							<span>Target</span>
							<input
								type="number"
								min="1"
								step="1"
								value={targetSizeMb}
								onchange={handleTargetMbInput}
								class="w-20 rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 font-mono text-xs text-zinc-100 tabular-nums focus:border-emerald-500 focus:outline-none"
							/>
							<span>MB</span>
						</label>
					{:else}
						<label class="flex items-center gap-1.5 text-zinc-400">
							<span>Target</span>
							<input
								type="number"
								min="10"
								step="10"
								value={targetSizeKb}
								onchange={handleTargetKbInput}
								class="w-20 rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 font-mono text-xs text-zinc-100 tabular-nums focus:border-emerald-500 focus:outline-none"
							/>
							<span>KB</span>
						</label>
					{/if}
				{/if}

				<div class="ml-auto flex items-center gap-2">
					<span class="text-zinc-500">Preset:</span>
					<select
						aria-label="Pilih preset konversi"
						onchange={(e) => {
							if (e.currentTarget.value) {
								void queueStore.applyPreset(e.currentTarget.value);
							}
						}}
						class="rounded border border-zinc-800 bg-zinc-950 px-2 py-1 text-xs text-zinc-300 focus:border-emerald-500 focus:outline-none"
					>
						<option value="">Custom</option>
						{#each queueStore.preferences.presets as preset}
							<option value={preset.id}>{preset.name}</option>
						{/each}
					</select>
				</div>
			</div>
		</header>

		<!-- Main Scrollable Queue Area -->
		<main bind:this={workspaceEl} class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-5">
			{#if queueStore.lastNotice}
				<div
					class="flex items-center justify-between gap-2 rounded-md border border-zinc-800 bg-zinc-900/80 px-3 py-2 text-xs text-zinc-300"
				>
					<span class="flex items-center gap-2">
						<Info class="h-3.5 w-3.5 shrink-0 text-emerald-400" />
						{queueStore.lastNotice}
					</span>
					<button
						type="button"
						onclick={() => (queueStore.lastNotice = null)}
						class="text-[11px] text-zinc-500 hover:text-zinc-200"
					>
						Tutup
					</button>
				</div>
			{/if}

			<DropZone
				categoryLabel={queueStore.activeFeature.label}
				acceptedExtensions={queueStore.activeFeature.acceptedExtensions}
				{isDragOver}
				compact={queueStore.items.length > 0}
				onPickFiles={() => void queueStore.pickAndEnqueueFiles()}
			/>

			{#if queueStore.activeCategory === 'web'}
				<WebToolsPanel
					options={queueStore.webOptions}
					isDesktop={queueStore.isDesktop}
					onChangeOptions={(next) => queueStore.setWebOptions(next)}
				/>
			{:else if queueStore.activeCategory === 'photo'}
				<PhotoToolsPanel
					options={queueStore.photoOptions}
					isDesktop={queueStore.isDesktop}
					onChangeOptions={(next) => queueStore.setPhotoOptions(next)}
				/>
			{:else if queueStore.activeCategory === 'video'}
				<VideoToolsPanel
					options={queueStore.videoOptions}
					hardware={queueStore.videoHardware}
					targetFormat={queueStore.activeTargetFormat}
					isDesktop={queueStore.isDesktop}
					onChangeOptions={(next) => queueStore.setVideoOptions(next)}
					onRefreshHardware={(force) => queueStore.refreshVideoHardware(force)}
				/>
			{:else if queueStore.activeCategory === 'doc'}
				<DocPdfPanel
					options={queueStore.pdfOptions}
					toolkit={queueStore.pdfToolkit}
					isDesktop={queueStore.isDesktop}
					onChangeOptions={(next) => queueStore.setPdfOptions(next)}
					onOpenEditor={(path) => (editingPdfPath = path)}
				/>
				<DocToolsPanel isDesktop={queueStore.isDesktop} />
			{:else if queueStore.activeCategory === 'ai'}
				<AiStudioPanel
					options={queueStore.aiOptions}
					models={queueStore.aiModels}
					runtime={queueStore.aiRuntime}
					completedAiItems={queueStore.items.filter(
						(i) => i.category === 'ai' && i.status === 'completed'
					)}
					targetFormat={queueStore.activeTargetFormat}
					isDesktop={queueStore.isDesktop}
					onChangeOptions={(next) => queueStore.setAiOptions(next)}
					onRefreshModels={() => queueStore.refreshAiState()}
					onCompareItem={(target) => (comparingItem = target)}
				/>
			{/if}

			{#if queueStore.items.length > 0}
				<section aria-label="Batch Queue" class="space-y-2">
					<div class="flex items-center justify-between px-0.5 text-[11px] text-zinc-500">
						<span>Antrian Batch ({queueStore.items.length} file)</span>
						<span>Streaming via tauri::ipc::Channel</span>
					</div>

					<div class="space-y-2">
						{#each queueStore.items as item (item.jobId)}
							<QueueItemRow
								{item}
								onCancel={(id) => void queueStore.cancelItem(id)}
								onRetry={(id) => void queueStore.retryItem(id)}
								onRemove={(id) => queueStore.removeItem(id)}
								onCompare={(target) => (comparingItem = target)}
							/>
						{/each}
					</div>
				</section>
			{/if}
		</main>

		<!-- Bottom Space Savings Calculator -->
		<SavingsBar
			totalInputBytes={queueStore.savings.totalInputBytes}
			totalOutputBytes={queueStore.savings.totalOutputBytes}
			totalSavedBytes={queueStore.savings.totalSavedBytes}
			savedMb={queueStore.savings.savedMb}
			savedPercent={queueStore.savings.savedPercent}
			queuedCount={queueStore.queuedCount}
			runningCount={queueStore.runningCount}
			completedCount={queueStore.completedCount}
			failedCount={queueStore.failedCount}
			onClearFinished={() => queueStore.clearFinished()}
		/>
	</div>

	{#if comparingItem}
		<BeforeAfterSlider
			title={comparingItem.fileName}
			beforeSrc={buildPreviewUrl(comparingItem.inputPath, 'full')}
			afterSrc={buildPreviewUrl(comparingItem.outputPath, 'full')}
			beforeLabel="Asli ({comparingItem.extension.toUpperCase()})"
			afterLabel="Hasil ({comparingItem.targetFormat.toUpperCase()})"
			beforeBytes={comparingItem.inputBytes}
			afterBytes={comparingItem.outputBytes}
			onClose={() => (comparingItem = null)}
		/>
	{/if}

	{#if editingPdfPath}
		<OfflinePdfEditor
			src={buildPreviewUrl(editingPdfPath, 'full')}
			fileName={editingPdfPath.split(/[\\/]/).pop() ?? editingPdfPath}
			onPickAnotherPdf={async () => {
				const files = await pickInputFiles(['pdf']);
				if (files.length > 0) editingPdfPath = files[0];
			}}
			onClose={() => (editingPdfPath = null)}
		/>
	{/if}

	{#if showSettings}
		<SettingsModal
			presets={queueStore.preferences.presets}
			watchRules={queueStore.preferences.watchRules ?? []}
			activeWatchers={queueStore.activeWatchers}
			isDesktop={queueStore.isDesktop}
			onClose={() => (showSettings = false)}
			onSavePreset={(preset) => queueStore.savePreset(preset)}
			onDeletePreset={(id) => queueStore.deletePresetById(id)}
			onApplyPreset={(id) => queueStore.applyPreset(id)}
			onImportPresets={(list) => queueStore.mergeImportedPresets(list)}
			onUpsertWatchRule={(rule) => queueStore.upsertWatchRule(rule)}
			onToggleWatchRule={(id, enabled) => queueStore.toggleWatchRule(id, enabled)}
			onRemoveWatchRule={(id) => queueStore.removeWatchRule(id)}
		/>
	{/if}
</div>
