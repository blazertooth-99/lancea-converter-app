<script lang="ts">
	import { onMount } from 'svelte';
	import { gsap } from 'gsap';
	import { getCurrentWebview } from '@tauri-apps/api/webview';
	import { listen } from '@tauri-apps/api/event';
	import { Play, Square, Plus, SlidersHorizontal, Info, FileEdit } from 'lucide-svelte';
	import Sidebar from '$lib/components/Sidebar.svelte';
	import DropZone from '$lib/components/DropZone.svelte';
	import CollapsiblePanel from '$lib/components/CollapsiblePanel.svelte';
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
	import { animateEnter } from '$lib/utils/motion';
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
	let expandedByCategory = $state<Record<CategoryId, boolean>>({
		photo: false,
		web: false,
		video: false,
		doc: false,
		ai: false
	});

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

	// Live concise summaries for CollapsiblePanel headers
	let photoSummary = $derived.by(() => {
		const wb =
			queueStore.photoOptions.whiteBalance === 'asShot'
				? 'As Shot'
				: queueStore.photoOptions.whiteBalance === 'auto'
					? 'Auto WB'
					: 'Daylight';
		const icc =
			queueStore.photoOptions.iccProfile === 'srgb'
				? 'sRGB'
				: queueStore.photoOptions.iccProfile === 'displayP3'
					? 'Display P3'
					: 'AdobeRGB';
		return [wb, icc, queueStore.photoOptions.bitDepth16 ? 'TIFF 16-bit' : null, 'Privasi EXIF']
			.filter(Boolean)
			.join(' · ');
	});

	let webSummary = $derived.by(() => {
		const active = [
			queueStore.webOptions.reversibleJxl ? 'JXL Reversibel' : null,
			queueStore.webOptions.losslessWebp ? 'WebP Lossless' : null,
			queueStore.webOptions.png8 ? 'PNG8' : null,
			`SVG ${queueStore.webOptions.svgScale}x`,
			'srcset & Ikon'
		].filter(Boolean);
		return active.join(' · ');
	});

	let videoSummary = $derived.by(() => {
		const codec = queueStore.videoOptions.codec.toUpperCase();
		const res = queueStore.videoOptions.scaleHeight
			? `${queueStore.videoOptions.scaleHeight}p`
			: 'Resolusi Asli';
		const hw = queueStore.videoOptions.forceCpu
			? 'CPU'
			: queueStore.videoHardware?.ffmpegFound
				? queueStore.videoHardware.activeBackend.toUpperCase()
				: 'Otomatis';
		return `${codec} · ${res} · ${hw}`;
	});

	let docSummary = $derived.by(() => {
		const parts = [
			`PDF ${queueStore.pdfOptions.imageDpi} DPI`,
			queueStore.pdfOptions.linearize ? 'Fast Web View' : null,
			'Toolkit, OCR & Tabel'
		].filter(Boolean);
		return parts.join(' · ');
	});

	let aiSummary = $derived.by(() => {
		if (queueStore.aiOptions.task === 'bgRemove') {
			const preset =
				queueStore.aiOptions.bgRemove.preset === 'fastCpu' ? 'Mode Cepat' : 'Mode Studio';
			return `Hapus Background · ${preset} · Smart Canvas`;
		}
		return `AI Upscaler ${queueStore.aiOptions.upscale.scale}x · Tile ${queueStore.aiOptions.upscale.tileSize}px`;
	});

	// Subtle category transition animation (GPU transform + opacity only)
	$effect(() => {
		const _cat = queueStore.activeCategory;
		if (!workspaceEl) return;
		const ctx = gsap.context(() => {
			animateEnter(workspaceEl!, { y: 6, fromOpacity: 0.55, duration: 0.18 });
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
			const composedTarget =
				typeof event.composedPath === 'function' ? event.composedPath()[0] : event.target;
			const target = (composedTarget instanceof HTMLElement ? composedTarget : event.target) as
				| HTMLElement
				| null;
			const isEditable =
				target?.tagName === 'INPUT' ||
				target?.tagName === 'TEXTAREA' ||
				target?.tagName === 'SELECT' ||
				target?.isContentEditable;
			const hasOpenModal = showSettings || Boolean(editingPdfPath) || Boolean(comparingItem);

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

			if (hasOpenModal) return;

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

	async function handleQuickOpenPdfEditor(): Promise<void> {
		if (!queueStore.isDesktop) {
			queueStore.lastNotice =
				'Jalankan via `npm run tauri dev` untuk membuka file PDF lokal di Editor Offline.';
			return;
		}
		const files = await pickInputFiles(['pdf']);
		if (files.length > 0) {
			editingPdfPath = files[0];
		}
	}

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
				'Mode preview browser tidak mengekspos path file lokal. Jalankan via `npm run tauri dev` untuk drag-and-drop lokal.';
		}
	}
</script>

<div
	class="flex h-screen w-screen overflow-hidden bg-canvas text-ink"
	ondragover={handleBrowserDragOver}
	ondragleave={handleBrowserDragLeave}
	ondrop={handleBrowserDrop}
	role="application"
	aria-label="Lancea Converter Desktop Workspace"
>
	<!-- Slim Warm Sidebar -->
	<Sidebar
		activeCategory={queueStore.activeCategory}
		poolStats={queueStore.poolStats}
		isDesktop={queueStore.isDesktop}
		isHydrated={queueStore.isHydrated}
		theme={queueStore.theme}
		activeWatchCount={queueStore.activeWatchers.length}
		onSelectCategory={(cat) => void queueStore.setCategory(cat)}
		onToggleTheme={() => void queueStore.toggleTheme()}
		onOpenSettings={() => (showSettings = true)}
	/>

	<!-- Main Workspace Shell -->
	<div class="flex min-w-0 flex-1 flex-col bg-canvas">
		<!-- Quiet Studio Header & Integrated Output Strip -->
		<header class="border-b border-line bg-canvas px-6 py-4">
			<div class="mx-auto w-full max-w-5xl space-y-3">
				<div class="flex flex-wrap items-center justify-between gap-3">
					<div class="min-w-0">
						<h1 class="text-base font-semibold tracking-tight text-ink">
							{queueStore.activeFeature.label}
						</h1>
						<p class="mt-0.5 truncate text-xs text-ink-muted">
							{queueStore.activeFeature.shortDescription}
						</p>
					</div>

					<!-- Primary Actions -->
					<div class="flex items-center gap-2">
						<button
							type="button"
							onclick={() => void queueStore.pickAndEnqueueFiles()}
							class="inline-flex items-center gap-1.5 rounded-lg border border-line-strong bg-surface px-3 py-1.5 text-xs font-medium text-ink transition-colors hover:bg-surface-subtle focus-visible:ring-2 focus-visible:ring-accent/40 focus-visible:outline-none"
						>
							<Plus class="h-3.5 w-3.5 text-accent" />
							Tambah File
						</button>

						{#if hasActiveJobs}
							<button
								type="button"
								onclick={() => void queueStore.cancelAll()}
								class="inline-flex items-center gap-1.5 rounded-lg border border-danger/35 bg-danger-soft px-3 py-1.5 text-xs font-medium text-danger transition-colors hover:border-danger/60 focus-visible:ring-2 focus-visible:ring-danger/40 focus-visible:outline-none"
							>
								<Square class="h-3 w-3 fill-current" />
								Batal Semua
							</button>
						{/if}

						<button
							type="button"
							disabled={!canStartBatch}
							onclick={() => void queueStore.startAllQueued()}
							class="inline-flex items-center gap-1.5 rounded-lg bg-accent px-3.5 py-1.5 text-xs font-medium text-accent-ink transition-colors hover:bg-accent-hover disabled:cursor-not-allowed disabled:border disabled:border-line disabled:bg-surface-subtle disabled:text-ink-muted focus-visible:ring-2 focus-visible:ring-accent/45 focus-visible:outline-none"
						>
							<Play class="h-3.5 w-3.5 fill-current" />
							Mulai Batch ({queueStore.queuedCount})
						</button>
					</div>
				</div>

				<!-- Integrated Output & Compression Strip -->
				<div
					class="flex flex-wrap items-center gap-3 rounded-xl border border-line bg-sidebar/65 px-3.5 py-2 text-xs"
				>
					<div class="flex items-center gap-1.5 text-ink-muted">
						<SlidersHorizontal class="h-3.5 w-3.5" />
						<span>Output</span>
					</div>

					<select
						aria-label="Format output"
						value={queueStore.activeTargetFormat}
						onchange={(e) => void queueStore.setTargetFormat(e.currentTarget.value)}
						class="rounded-md border border-line-strong bg-surface px-2.5 py-1 font-mono text-xs text-ink uppercase focus:border-accent focus:outline-none"
					>
						{#each queueStore.activeFeature.targetFormats as fmt}
							<option value={fmt}>{fmt.toUpperCase()}</option>
						{/each}
					</select>

					<div class="h-4 w-px bg-line"></div>

					<select
						aria-label="Mode kompresi"
						value={currentModeKind}
						onchange={(e) =>
							handleCompressionKindChange(e.currentTarget.value as CompressionMode['mode'])}
						class="rounded-md border border-line-strong bg-surface px-2.5 py-1 text-xs text-ink focus:border-accent focus:outline-none"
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
						<label class="flex items-center gap-2 text-ink-muted">
							<span>Kualitas</span>
							<input
								type="range"
								min="50"
								max="100"
								value={qualityValue}
								oninput={handleQualityInput}
								class="h-1 w-20 cursor-pointer"
							/>
							<span class="w-7 font-mono font-medium text-ink tabular-nums">{qualityValue}</span>
						</label>
					{:else if currentModeKind === 'targetSize'}
						{#if queueStore.activeCategory === 'video'}
							<label class="flex items-center gap-1.5 text-ink-muted">
								<span>Target</span>
								<input
									type="number"
									min="1"
									step="1"
									value={targetSizeMb}
									onchange={handleTargetMbInput}
									class="w-20 rounded-md border border-line-strong bg-surface px-2 py-0.5 font-mono text-xs text-ink tabular-nums focus:border-accent focus:outline-none"
								/>
								<span>MB</span>
							</label>
						{:else}
							<label class="flex items-center gap-1.5 text-ink-muted">
								<span>Target</span>
								<input
									type="number"
									min="10"
									step="10"
									value={targetSizeKb}
									onchange={handleTargetKbInput}
									class="w-20 rounded-md border border-line-strong bg-surface px-2 py-0.5 font-mono text-xs text-ink tabular-nums focus:border-accent focus:outline-none"
								/>
								<span>KB</span>
							</label>
						{/if}
					{/if}

					<div class="ml-auto flex items-center gap-2">
						<span class="text-ink-muted">Preset</span>
						<select
							aria-label="Pilih preset konversi"
							onchange={(e) => {
								if (e.currentTarget.value) {
									void queueStore.applyPreset(e.currentTarget.value);
								}
							}}
							class="max-w-44 truncate rounded-md border border-line bg-surface px-2.5 py-1 text-xs text-ink-secondary focus:border-accent focus:outline-none"
						>
							<option value="">Custom</option>
							{#each queueStore.preferences.presets as preset}
								<option value={preset.id}>{preset.name}</option>
							{/each}
						</select>
					</div>
				</div>
			</div>
		</header>

		<!-- Main Scrollable Workspace -->
		<main class="min-h-0 flex-1 overflow-y-auto px-6 py-5">
			<div bind:this={workspaceEl} class="mx-auto flex w-full max-w-5xl flex-col gap-4">
				{#if queueStore.lastNotice}
					<div
						class="flex items-center justify-between gap-3 rounded-xl border border-line bg-surface px-3.5 py-2.5 text-xs text-ink-secondary"
					>
						<span class="flex items-center gap-2">
							<Info class="h-3.5 w-3.5 shrink-0 text-accent" />
							{queueStore.lastNotice}
						</span>
						<button
							type="button"
							onclick={() => (queueStore.lastNotice = null)}
							class="shrink-0 text-[11px] font-medium text-ink-muted transition-colors hover:text-ink"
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

				<!-- Progressive Disclosure Category Options -->
				{#if queueStore.activeCategory === 'photo'}
					<CollapsiblePanel
						title="Opsi Fotografi"
						summary={photoSummary}
						bind:expanded={expandedByCategory.photo}
					>
						<PhotoToolsPanel
							options={queueStore.photoOptions}
							isDesktop={queueStore.isDesktop}
							onChangeOptions={(next) => queueStore.setPhotoOptions(next)}
						/>
					</CollapsiblePanel>
				{:else if queueStore.activeCategory === 'web'}
					<CollapsiblePanel
						title="Opsi Web & Vektor"
						summary={webSummary}
						bind:expanded={expandedByCategory.web}
					>
						<WebToolsPanel
							options={queueStore.webOptions}
							isDesktop={queueStore.isDesktop}
							onChangeOptions={(next) => queueStore.setWebOptions(next)}
						/>
					</CollapsiblePanel>
				{:else if queueStore.activeCategory === 'video'}
					<CollapsiblePanel
						title="Opsi Video & Hardware"
						summary={videoSummary}
						bind:expanded={expandedByCategory.video}
					>
						<VideoToolsPanel
							options={queueStore.videoOptions}
							hardware={queueStore.videoHardware}
							targetFormat={queueStore.activeTargetFormat}
							isDesktop={queueStore.isDesktop}
							onChangeOptions={(next) => queueStore.setVideoOptions(next)}
							onRefreshHardware={(force) => queueStore.refreshVideoHardware(force)}
						/>
					</CollapsiblePanel>
				{:else if queueStore.activeCategory === 'doc'}
					<CollapsiblePanel
						title="Opsi Dokumen & PDF"
						summary={docSummary}
						bind:expanded={expandedByCategory.doc}
					>
						{#snippet headerAction()}
							<button
								type="button"
								onclick={() => void handleQuickOpenPdfEditor()}
								class="inline-flex items-center gap-1.5 rounded-lg border border-accent/30 bg-accent-soft px-2.5 py-1 text-[11px] font-medium text-accent transition-colors hover:bg-accent hover:text-accent-ink focus-visible:ring-2 focus-visible:ring-accent/40 focus-visible:outline-none"
							>
								<FileEdit class="h-3 w-3" />
								Buka Editor PDF
							</button>
						{/snippet}
						<div class="space-y-4">
							<DocPdfPanel
								options={queueStore.pdfOptions}
								toolkit={queueStore.pdfToolkit}
								isDesktop={queueStore.isDesktop}
								onChangeOptions={(next) => queueStore.setPdfOptions(next)}
								onOpenEditor={(path) => (editingPdfPath = path)}
							/>
							<div class="border-t border-line pt-4">
								<DocToolsPanel isDesktop={queueStore.isDesktop} />
							</div>
						</div>
					</CollapsiblePanel>
				{:else if queueStore.activeCategory === 'ai'}
					<CollapsiblePanel
						title="Opsi AI Studio"
						summary={aiSummary}
						bind:expanded={expandedByCategory.ai}
					>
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
					</CollapsiblePanel>
				{/if}

				{#if queueStore.items.length > 0}
					<section aria-label="Antrian Batch" class="space-y-2.5 pt-1">
						<div class="flex items-center justify-between px-0.5 text-xs text-ink-muted">
							<span class="font-medium text-ink-secondary">
								Antrian · {queueStore.items.length} file
							</span>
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
			</div>
		</main>

		<!-- Bottom Space Savings Footer -->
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
			theme={queueStore.theme}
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
