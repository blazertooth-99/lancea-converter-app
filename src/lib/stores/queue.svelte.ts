import { PHOTO_FEATURE, RAW_EXTENSIONS, type FeatureDomainConfig } from '$lib/features/photo';
import { WEB_FEATURE } from '$lib/features/web';
import { VIDEO_FEATURE } from '$lib/features/video';
import { DOC_FEATURE } from '$lib/features/doc';
import { AI_FEATURE } from '$lib/features/ai';
import {
	buildPreviewUrl,
	cancelAllJobs,
	cancelJob,
	deriveOutputPath,
	generateThumbnail,
	getAiRuntimeInfo,
	getPoolStats,
	inspectFiles,
	isDesktopRuntime,
	listAiModels,
	listWatchFolders,
	pickInputFiles,
	probePdfToolkit,
	probeVideoHardware,
	startWatchFolder,
	stopWatchFolder,
	submitJob,
	takeOpenWithFiles
} from '$lib/ipc/converter';
import {
	getCachedThumbnail,
	listJobHistory,
	putCachedThumbnail,
	recordJobHistory
} from '$lib/storage/indexeddb';
import {
	DEFAULT_PREFERENCES,
	loadPreferences,
	savePreferences
} from '$lib/storage/preferences';
import {
	formatJobError,
	type AiJobOptions,
	type AiModelStatus,
	type AiRuntimeReport,
	type AppPreferences,
	type BatchQueueItem,
	type CategoryId,
	type CompressionMode,
	type ConversionPreset,
	type JobHistoryRecord,
	type JobProgressEvent,
	type PdfCompressionOptions,
	type PdfToolkitReport,
	type PhotoRawOptions,
	type PoolStats,
	type ThemeMode,
	type VideoEngineOptions,
	type VideoHardwareReport,
	type WatchFolderFileEvent,
	type WatchRule,
	type WatchRuleStatus,
	type WebEngineOptions,
	type WorkerPoolKind
} from '$lib/types/job';

export const THEME_STORAGE_KEY = 'lancea_theme_v1';

export function applyThemeToDocument(mode: ThemeMode): void {
	if (typeof document !== 'undefined') {
		document.documentElement.dataset.theme = mode;
	}
	try {
		if (typeof localStorage !== 'undefined') {
			localStorage.setItem(THEME_STORAGE_KEY, mode);
		}
	} catch {
		// Ignore storage restrictions
	}
}

export const CATEGORY_MAP: Record<CategoryId, FeatureDomainConfig> = {
	photo: PHOTO_FEATURE,
	web: WEB_FEATURE,
	video: VIDEO_FEATURE,
	doc: DOC_FEATURE,
	ai: AI_FEATURE
};

export const PRIMARY_CATEGORIES: CategoryId[] = ['photo', 'web', 'video', 'doc'];

function createJobId(): string {
	if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
		return crypto.randomUUID();
	}
	return `job-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`;
}

class BatchQueueStore {
	items = $state<BatchQueueItem[]>([]);
	history = $state<JobHistoryRecord[]>([]);
	preferences = $state<AppPreferences>(structuredClone(DEFAULT_PREFERENCES));
	poolStats = $state<PoolStats | null>(null);
	isDesktop = $state<boolean>(isDesktopRuntime());
	isHydrated = $state<boolean>(false);
	lastNotice = $state<string | null>(null);
	webOptions = $state<WebEngineOptions>({
		reversibleJxl: false,
		losslessWebp: false,
		png8: false,
		svgScale: 2
	});
	photoOptions = $state<PhotoRawOptions>({
		whiteBalance: 'asShot',
		iccProfile: 'srgb',
		bitDepth16: false
	});
	videoOptions = $state<VideoEngineOptions>({
		codec: 'h264',
		bitDepth10: false,
		crf: null,
		compressAudioOnRemux: false,
		stripMetadata: true,
		scaleHeight: null,
		useGpuFilters: false,
		extractFrame: false,
		frameTimestampSecs: 1,
		customFfmpegPath: '',
		forceCpu: false
	});
	videoHardware = $state<VideoHardwareReport | null>(null);
	aiOptions = $state<AiJobOptions>({
		task: 'bgRemove',
		bgRemove: {
			preset: 'fastCpu',
			modelId: 'isnet-general',
			canvas: {
				background: { kind: 'transparent' },
				autoTrim: false,
				paddingPx: 0,
				cornerRadiusPx: 0
			}
		},
		upscale: {
			scale: '4',
			modelName: 'realesrgan-x4plus',
			tileSize: 256,
			customBinaryPath: ''
		}
	});
	aiModels = $state<AiModelStatus[]>([]);
	aiRuntime = $state<AiRuntimeReport | null>(null);
	pdfOptions = $state<PdfCompressionOptions>({
		imageDpi: 150,
		linearize: true,
		customQpdfPath: '',
		customPdfcpuPath: ''
	});
	pdfToolkit = $state<PdfToolkitReport | null>(null);
	activeWatchers = $state<WatchRuleStatus[]>([]);

	activeCategory = $derived<CategoryId>(this.preferences.activeCategory);
	theme = $derived<ThemeMode>(this.preferences.theme === 'dark' ? 'dark' : 'light');
	activeFeature = $derived<FeatureDomainConfig>(CATEGORY_MAP[this.activeCategory]);
	activeTargetFormat = $derived<string>(
		this.preferences.targetFormatByCategory[this.activeCategory] ??
			this.activeFeature.defaultTargetFormat
	);

	queuedCount = $derived(this.items.filter((i) => i.status === 'queued').length);
	runningCount = $derived(this.items.filter((i) => i.status === 'running').length);
	completedCount = $derived(this.items.filter((i) => i.status === 'completed').length);
	failedCount = $derived(this.items.filter((i) => i.status === 'failed').length);
	cancelledCount = $derived(this.items.filter((i) => i.status === 'cancelled').length);

	savings = $derived.by(() => {
		const completed = this.items.filter((i) => i.status === 'completed');
		const totalInputBytes = completed.reduce((acc, item) => acc + item.inputBytes, 0);
		const totalOutputBytes = completed.reduce(
			(acc, item) => acc + (item.outputBytes ?? item.inputBytes),
			0
		);
		const totalSavedBytes = totalInputBytes - totalOutputBytes;
		const savedMb = totalSavedBytes / (1024 * 1024);
		const savedPercent = totalInputBytes > 0 ? (totalSavedBytes / totalInputBytes) * 100 : 0;

		return {
			totalInputBytes,
			totalOutputBytes,
			totalSavedBytes,
			savedMb,
			savedPercent,
			completedCount: completed.length
		};
	});

	async init(): Promise<void> {
		this.isDesktop = isDesktopRuntime();
		const [prefs, history, stats] = await Promise.all([
			loadPreferences(),
			listJobHistory(30).catch(() => []),
			getPoolStats().catch(() => null)
		]);
		this.preferences = prefs;
		applyThemeToDocument(this.theme);
		this.history = history;
		this.poolStats = stats;
		this.isHydrated = true;
		void this.refreshVideoHardware(false);
		void this.refreshAiState();
		void this.refreshPdfToolkit();
		void this.restoreWatchRules();
		void this.consumeOpenWithFiles();
	}

	async setTheme(mode: ThemeMode): Promise<void> {
		this.preferences = { ...this.preferences, theme: mode };
		applyThemeToDocument(mode);
		await savePreferences(this.preferences);
	}

	async toggleTheme(): Promise<void> {
		await this.setTheme(this.theme === 'dark' ? 'light' : 'dark');
	}

	async restoreWatchRules(): Promise<void> {
		if (!this.isDesktop) return;
		const rules = this.preferences.watchRules ?? [];
		for (const rule of rules) {
			if (rule.enabled) {
				await startWatchFolder(rule).catch(() => null);
			}
		}
		this.activeWatchers = await listWatchFolders().catch(() => []);
	}

	async consumeOpenWithFiles(): Promise<void> {
		if (!this.isDesktop) return;
		const files = await takeOpenWithFiles().catch(() => []);
		if (files.length > 0) {
			await this.enqueuePaths(files);
			this.lastNotice = `${files.length} file dibuka melalui OS "Open With".`;
		}
	}

	async savePreset(preset: ConversionPreset): Promise<void> {
		const existingIdx = this.preferences.presets.findIndex((p) => p.id === preset.id);
		const nextPresets = [...this.preferences.presets];
		if (existingIdx >= 0) {
			nextPresets[existingIdx] = preset;
		} else {
			nextPresets.push(preset);
		}
		this.preferences = { ...this.preferences, presets: nextPresets };
		await savePreferences(this.preferences);
		this.lastNotice = `Preset "${preset.name}" disimpan.`;
	}

	async deletePresetById(presetId: string): Promise<void> {
		const nextPresets = this.preferences.presets.filter((p) => p.id !== presetId);
		if (nextPresets.length === 0) return;
		this.preferences = { ...this.preferences, presets: nextPresets };
		await savePreferences(this.preferences);
	}

	async mergeImportedPresets(imported: ConversionPreset[]): Promise<number> {
		const map = new Map<string, ConversionPreset>();
		for (const p of this.preferences.presets) map.set(p.id, p);
		for (const p of imported) map.set(p.id, p);
		this.preferences = { ...this.preferences, presets: Array.from(map.values()) };
		await savePreferences(this.preferences);
		this.lastNotice = `${imported.length} preset berhasil diimpor.`;
		return imported.length;
	}

	async upsertWatchRule(rule: WatchRule): Promise<void> {
		const current = this.preferences.watchRules ?? [];
		const idx = current.findIndex((r) => r.id === rule.id);
		const next = [...current];
		if (idx >= 0) {
			next[idx] = rule;
		} else {
			next.push(rule);
		}
		this.preferences = { ...this.preferences, watchRules: next };
		await savePreferences(this.preferences);

		if (this.isDesktop) {
			if (rule.enabled) {
				await startWatchFolder(rule);
			} else {
				await stopWatchFolder(rule.id);
			}
			this.activeWatchers = await listWatchFolders().catch(() => []);
		}
	}

	async toggleWatchRule(ruleId: string, enabled: boolean): Promise<void> {
		const current = this.preferences.watchRules ?? [];
		const target = current.find((r) => r.id === ruleId);
		if (!target) return;
		await this.upsertWatchRule({ ...target, enabled });
	}

	async removeWatchRule(ruleId: string): Promise<void> {
		if (this.isDesktop) {
			await stopWatchFolder(ruleId).catch(() => false);
			this.activeWatchers = await listWatchFolders().catch(() => []);
		}
		const next = (this.preferences.watchRules ?? []).filter((r) => r.id !== ruleId);
		this.preferences = { ...this.preferences, watchRules: next };
		await savePreferences(this.preferences);
	}

	async enqueueWatchedFile(event: WatchFolderFileEvent): Promise<void> {
		const probes = await inspectFiles([event.inputPath]);
		if (probes.length === 0 || !probes[0].readable) return;
		const probe = probes[0];
		const pool: WorkerPoolKind = event.category === 'ai' ? 'gpuAi' : 'cpu';
		const jobId = createJobId();

		const item: BatchQueueItem = {
			jobId,
			fileName: probe.fileName,
			inputPath: probe.path,
			outputPath: event.outputPath,
			extension: probe.extension,
			category: event.category,
			targetFormat: event.targetFormat,
			compressionMode: event.compressionMode,
			pool,
			inputBytes: probe.sizeBytes,
			outputBytes: null,
			savedBytes: 0,
			savedPercent: 0,
			progress: 0,
			stage: 'Watch Folder → Auto',
			status: 'queued',
			error: null,
			durationMs: null,
			addedAt: Date.now()
		};

		this.items = [item, ...this.items];
		await this.dispatchJob(jobId);
		await this.refreshPoolStats();
	}

	async refreshPdfToolkit(): Promise<void> {
		this.pdfToolkit = await probePdfToolkit(
			this.pdfOptions.customQpdfPath || null,
			this.pdfOptions.customPdfcpuPath || null
		).catch(() => null);
	}

	async refreshAiState(): Promise<void> {
		const [models, runtime] = await Promise.all([
			listAiModels().catch(() => []),
			getAiRuntimeInfo(this.aiOptions.upscale.customBinaryPath || null).catch(() => null)
		]);
		this.aiModels = models;
		this.aiRuntime = runtime;
	}

	async refreshVideoHardware(forceRefresh = false): Promise<void> {
		this.videoHardware = await probeVideoHardware(
			this.videoOptions.customFfmpegPath || null,
			forceRefresh
		).catch(() => null);
	}

	async refreshPoolStats(): Promise<void> {
		this.poolStats = await getPoolStats().catch(() => null);
	}

	async setCategory(category: CategoryId): Promise<void> {
		if (this.preferences.activeCategory === category) return;
		this.preferences = {
			...this.preferences,
			activeCategory: category
		};
		await savePreferences(this.preferences);
	}

	async setTargetFormat(format: string): Promise<void> {
		this.preferences = {
			...this.preferences,
			targetFormatByCategory: {
				...this.preferences.targetFormatByCategory,
				[this.activeCategory]: format
			}
		};
		await savePreferences(this.preferences);
	}

	async setCompressionMode(mode: CompressionMode): Promise<void> {
		this.preferences = {
			...this.preferences,
			defaultCompressionMode: mode
		};
		await savePreferences(this.preferences);
	}

	setWebOptions(next: WebEngineOptions): void {
		this.webOptions = next;
	}

	setPhotoOptions(next: PhotoRawOptions): void {
		this.photoOptions = next;
	}

	setVideoOptions(next: VideoEngineOptions): void {
		const pathChanged = next.customFfmpegPath !== this.videoOptions.customFfmpegPath;
		this.videoOptions = next;
		if (pathChanged) {
			void this.refreshVideoHardware(true);
		}
	}

	setAiOptions(next: AiJobOptions): void {
		const pathChanged =
			next.upscale.customBinaryPath !== this.aiOptions.upscale.customBinaryPath;
		this.aiOptions = next;
		if (pathChanged) {
			void this.refreshAiState();
		}
	}

	setPdfOptions(next: PdfCompressionOptions): void {
		this.pdfOptions = next;
	}

	async applyPreset(presetId: string): Promise<void> {
		const preset = this.preferences.presets.find((p) => p.id === presetId);
		if (!preset) return;
		this.preferences = {
			...this.preferences,
			activeCategory: preset.category,
			outputSuffix: preset.outputSuffix,
			defaultCompressionMode: structuredClone(preset.compressionMode),
			targetFormatByCategory: {
				...this.preferences.targetFormatByCategory,
				[preset.category]: preset.targetFormat
			}
		};
		await savePreferences(this.preferences);
		this.lastNotice = `Preset aktif: ${preset.name}`;
	}

	async pickAndEnqueueFiles(): Promise<void> {
		if (!this.isDesktop) {
			this.lastNotice =
				'Mode browser preview: jalankan melalui `npm run tauri dev` untuk akses disk lokal & konversi nyata.';
			return;
		}

		const paths = await pickInputFiles(this.activeFeature.acceptedExtensions);
		if (paths.length > 0) {
			await this.enqueuePaths(paths);
		}
	}

	async enqueuePaths(paths: string[]): Promise<void> {
		const uniquePaths = Array.from(new Set(paths.map((p) => p.trim()).filter(Boolean)));
		if (uniquePaths.length === 0) return;

		const probes = await inspectFiles(uniquePaths);
		const category = this.activeCategory;
		const targetFormat = this.activeTargetFormat;
		const compressionMode = structuredClone(this.preferences.defaultCompressionMode);
		const pool: WorkerPoolKind = this.activeFeature.pool === 'gpu_ai' ? 'gpuAi' : 'cpu';

		const newItems: BatchQueueItem[] = probes.map((probe) => {
			const hasError = !probe.readable || probe.error !== null;
			return {
				jobId: createJobId(),
				fileName: probe.fileName,
				inputPath: probe.path,
				outputPath: deriveOutputPath(probe.path, targetFormat, this.preferences.outputSuffix),
				extension: probe.extension,
				category,
				targetFormat,
				compressionMode,
				pool,
				inputBytes: probe.sizeBytes,
				outputBytes: null,
				savedBytes: 0,
				savedPercent: 0,
				progress: 0,
				stage: hasError ? 'File error' : 'Siap diproses',
				status: hasError ? 'failed' : 'queued',
				error: probe.error,
				durationMs: null,
				addedAt: Date.now()
			};
		});

		this.items = [...newItems, ...this.items];
		this.lastNotice = null;

		// Hydrate thumbnails asynchronously:
		// - RAW files use `lancea-preview://` (`unpack_thumb` without full demosaicing)
		// - Standard raster files use IndexedDB cache -> `libvips::thumbnail` shrink-on-load
		for (const item of newItems) {
			if (item.status === 'queued' && (item.category === 'web' || item.category === 'photo')) {
				if (RAW_EXTENSIONS.includes(item.extension.toLowerCase()) && this.isDesktop) {
					this.updateItem(item.jobId, {
						thumbnailUrl: buildPreviewUrl(item.inputPath, 'thumb')
					});
				} else {
					void this.hydrateThumbnail(item.jobId, item.inputPath, item.inputBytes);
				}
			}
		}
	}

	private async hydrateThumbnail(
		jobId: string,
		inputPath: string,
		inputBytes: number
	): Promise<void> {
		const cacheKey = `${inputPath}:${inputBytes}`;
		try {
			const cached = await getCachedThumbnail(cacheKey).catch(() => null);
			if (cached) {
				this.updateItem(jobId, { thumbnailUrl: cached.dataUrl });
				return;
			}

			if (!this.isDesktop) return;
			const generated = await generateThumbnail(inputPath, 160).catch(() => null);
			if (!generated) return;

			this.updateItem(jobId, { thumbnailUrl: generated.dataUrl });
			void putCachedThumbnail({
				cacheKey,
				inputPath,
				dataUrl: generated.dataUrl,
				width: generated.width,
				height: generated.height,
				updatedAt: Date.now()
			}).catch(() => {});
		} catch {
			// Thumbnail preview is best-effort and must never block conversion.
		}
	}

	async startAllQueued(): Promise<void> {
		const queued = this.items.filter((i) => i.status === 'queued');
		if (queued.length === 0) return;

		await Promise.all(queued.map((item) => this.dispatchJob(item.jobId)));
		await this.refreshPoolStats();
	}

	async retryItem(jobId: string): Promise<void> {
		const item = this.items.find((i) => i.jobId === jobId);
		if (!item) return;

		this.updateItem(jobId, {
			status: 'queued',
			progress: 0,
			stage: 'Antri ulang',
			error: null,
			outputBytes: null,
			savedBytes: 0,
			savedPercent: 0,
			durationMs: null
		});

		await this.dispatchJob(jobId);
	}

	private async dispatchJob(jobId: string): Promise<void> {
		const item = this.items.find((i) => i.jobId === jobId);
		if (!item) return;

		try {
			await submitJob(
				{
					jobId: item.jobId,
					inputPath: item.inputPath,
					outputPath: item.outputPath,
					category: item.category,
					targetFormat: item.targetFormat,
					compressionMode: item.compressionMode,
					pool: item.pool,
					options:
						item.category === 'photo'
							? { ...this.photoOptions, ...this.webOptions }
							: item.category === 'web'
								? { ...this.webOptions }
								: item.category === 'video'
									? {
											...this.videoOptions,
											customFfmpegPath: this.videoOptions.customFfmpegPath || null
										}
									: item.category === 'ai'
										? {
												...this.aiOptions,
												upscale: {
													...this.aiOptions.upscale,
													customBinaryPath: this.aiOptions.upscale.customBinaryPath || null
												}
											}
										: item.category === 'doc'
											? {
													...this.pdfOptions,
													customQpdfPath: this.pdfOptions.customQpdfPath || null,
													customPdfcpuPath: this.pdfOptions.customPdfcpuPath || null
												}
											: undefined
				},
				(event) => this.handleProgressEvent(event)
			);
		} catch (err) {
			const jobError =
				err && typeof err === 'object' && 'code' in err
					? (err as NonNullable<BatchQueueItem['error']>)
					: {
							code: 'engineFailure' as const,
							detail: err instanceof Error ? err.message : String(err)
						};
			this.updateItem(jobId, {
				status: 'failed',
				stage: 'Gagal',
				error: jobError
			});
		}
	}

	private handleProgressEvent(event: JobProgressEvent): void {
		switch (event.event) {
			case 'queued':
				this.updateItem(event.data.jobId, {
					status: 'queued',
					inputBytes: event.data.inputBytes,
					stage: 'Menunggu slot worker'
				});
				break;

			case 'started':
				this.updateItem(event.data.jobId, {
					status: 'running',
					pool: event.data.pool,
					inputBytes: event.data.inputBytes,
					progress: 1,
					stage: event.data.pool === 'gpuAi' ? 'GPU/AI Worker aktif' : 'CPU Worker aktif'
				});
				void this.refreshPoolStats();
				break;

			case 'progress':
				this.updateItem(event.data.jobId, {
					status: 'running',
					progress: Math.max(0, Math.min(100, event.data.percent)),
					stage: event.data.stage
				});
				break;

			case 'videoProgress':
				this.updateItem(event.data.jobId, {
					status: 'running',
					progress: Math.max(0, Math.min(100, event.data.percent)),
					stage: event.data.stage,
					fps: event.data.fps ?? null,
					etaSecs: event.data.etaSecs ?? null
				});
				break;

			case 'completed': {
				const res = event.data;
				const isAlreadyOptimal = Boolean(res.alreadyOptimal);
				this.updateItem(res.jobId, {
					status: 'completed',
					progress: 100,
					stage: isAlreadyOptimal ? 'Sudah Optimal' : 'Selesai',
					alreadyOptimal: isAlreadyOptimal,
					inputBytes: res.inputBytes,
					outputBytes: res.outputBytes,
					savedBytes: res.savedBytes,
					savedPercent: res.savedPercent,
					durationMs: res.durationMs,
					error: null
				});
				this.persistHistory(res.jobId, 'completed');
				void this.refreshPoolStats();
				break;
			}

			case 'cancelled':
				this.updateItem(event.data.jobId, {
					status: 'cancelled',
					stage: 'Dibatalkan',
					error: { code: 'cancelled' }
				});
				this.persistHistory(event.data.jobId, 'cancelled', 'Dibatalkan oleh pengguna');
				void this.refreshPoolStats();
				break;

			case 'failed':
				this.updateItem(event.data.jobId, {
					status: 'failed',
					stage: 'Gagal',
					error: event.data.error
				});
				this.persistHistory(event.data.jobId, 'failed', formatJobError(event.data.error));
				void this.refreshPoolStats();
				break;
		}
	}

	private persistHistory(
		jobId: string,
		status: 'completed' | 'failed' | 'cancelled',
		errorSummary?: string
	): void {
		const item = this.items.find((i) => i.jobId === jobId);
		if (!item) return;

		const record: JobHistoryRecord = {
			jobId: item.jobId,
			fileName: item.fileName,
			inputPath: item.inputPath,
			outputPath: item.outputPath,
			category: item.category,
			targetFormat: item.targetFormat,
			inputBytes: item.inputBytes,
			outputBytes: item.outputBytes ?? 0,
			savedBytes: item.savedBytes,
			savedPercent: item.savedPercent,
			durationMs: item.durationMs ?? 0,
			status,
			errorSummary,
			completedAt: Date.now()
		};

		this.history = [record, ...this.history.filter((h) => h.jobId !== jobId)].slice(0, 30);
		void recordJobHistory(record).catch((err) =>
			console.error('[indexeddb] Failed to record history:', err)
		);
	}

	async cancelItem(jobId: string): Promise<void> {
		const item = this.items.find((i) => i.jobId === jobId);
		if (!item) return;

		if (item.status === 'queued' || item.status === 'running') {
			const cancelledInBackend = await cancelJob(jobId).catch(() => false);
			if (!cancelledInBackend) {
				this.updateItem(jobId, {
					status: 'cancelled',
					stage: 'Dibatalkan',
					error: { code: 'cancelled' }
				});
			}
		}
	}

	async cancelAll(): Promise<void> {
		await cancelAllJobs().catch(() => 0);
		this.items = this.items.map((item) =>
			item.status === 'queued' || item.status === 'running'
				? {
						...item,
						status: 'cancelled',
						stage: 'Dibatalkan',
						error: { code: 'cancelled' }
					}
				: item
		);
		await this.refreshPoolStats();
	}

	removeItem(jobId: string): void {
		this.items = this.items.filter((i) => i.jobId !== jobId);
	}

	clearFinished(): void {
		this.items = this.items.filter((i) => i.status === 'queued' || i.status === 'running');
	}

	private updateItem(jobId: string, patch: Partial<BatchQueueItem>): void {
		this.items = this.items.map((item) => (item.jobId === jobId ? { ...item, ...patch } : item));
	}
}

export const queueStore = new BatchQueueStore();
