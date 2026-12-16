export type CategoryId = 'photo' | 'web' | 'video' | 'doc' | 'ai';

export type WorkerPoolKind = 'cpu' | 'gpuAi';

export type CompressionMode =
	| { mode: 'lossless' }
	| { mode: 'visuallyLossless'; quality: number }
	| { mode: 'targetSize'; targetBytes: number };

export interface JobRequest {
	jobId: string;
	inputPath: string;
	outputPath: string;
	category: CategoryId;
	targetFormat: string;
	compressionMode: CompressionMode;
	pool: WorkerPoolKind;
	options?: Record<string, unknown>;
}

export interface JobResult {
	jobId: string;
	inputPath: string;
	outputPath: string;
	inputBytes: number;
	outputBytes: number;
	savedBytes: number;
	savedPercent: number;
	durationMs: number;
	alreadyOptimal?: boolean;
}

export type JobError =
	| { code: 'inputNotFound'; path: string }
	| { code: 'permissionDenied'; path: string; detail: string }
	| { code: 'corruptOrUnreadable'; path: string; detail: string }
	| { code: 'diskFull'; path: string; detail: string }
	| { code: 'unsupportedFormat'; format: string }
	| { code: 'invalidConfiguration'; detail: string }
	| { code: 'cancelled' }
	| { code: 'engineFailure'; detail: string }
	| { code: 'io'; path: string; detail: string };

export type JobProgressEvent =
	| { event: 'queued'; data: { jobId: string; inputBytes: number } }
	| { event: 'started'; data: { jobId: string; pool: WorkerPoolKind; inputBytes: number } }
	| { event: 'progress'; data: { jobId: string; percent: number; stage: string } }
	| {
			event: 'videoProgress';
			data: {
				jobId: string;
				percent: number;
				stage: string;
				fps?: number;
				etaSecs?: number;
			};
	  }
	| { event: 'completed'; data: JobResult }
	| { event: 'cancelled'; data: { jobId: string } }
	| { event: 'failed'; data: { jobId: string; error: JobError } };

export interface FileProbe {
	path: string;
	fileName: string;
	extension: string;
	sizeBytes: number;
	readable: boolean;
	error: JobError | null;
}

export interface PoolStats {
	totalLogicalCores: number;
	cpuConcurrency: number;
	cpuActive: number;
	gpuAiConcurrency: number;
	gpuAiActive: number;
	activeJobs: number;
}

export type QueueItemStatus = 'queued' | 'running' | 'completed' | 'cancelled' | 'failed';

export interface BatchQueueItem {
	jobId: string;
	fileName: string;
	inputPath: string;
	outputPath: string;
	extension: string;
	category: CategoryId;
	targetFormat: string;
	compressionMode: CompressionMode;
	pool: WorkerPoolKind;
	inputBytes: number;
	outputBytes: number | null;
	savedBytes: number;
	savedPercent: number;
	progress: number;
	stage: string;
	fps?: number | null;
	etaSecs?: number | null;
	status: QueueItemStatus;
	alreadyOptimal?: boolean;
	thumbnailUrl?: string | null;
	error: JobError | null;
	durationMs: number | null;
	addedAt: number;
}

export interface WebEngineOptions {
	reversibleJxl: boolean;
	losslessWebp: boolean;
	png8: boolean;
	svgScale: number;
}

export type WhiteBalanceMode = 'asShot' | 'auto' | 'daylight';
export type IccColorSpace = 'srgb' | 'displayP3' | 'adobeRgb';

export interface PhotoRawOptions {
	whiteBalance: WhiteBalanceMode;
	iccProfile: IccColorSpace;
	bitDepth16: boolean;
}

export type HwAccelBackend = 'nvenc' | 'qsv' | 'amf' | 'videoToolbox' | 'vaapi' | 'cpu';
export type VideoCodec = 'h264' | 'hevc' | 'av1' | 'vp9';
export type FfmpegBinarySource = 'customPath' | 'sidecar' | 'systemPath' | 'missing';

export interface HwBackendStatus {
	backend: HwAccelBackend;
	label: string;
	available: boolean;
	encoders: string[];
}

export interface VideoHardwareReport {
	ffmpegFound: boolean;
	ffmpegPath: string | null;
	binarySource: FfmpegBinarySource;
	versionLine: string | null;
	lgplCompliant: boolean;
	activeBackend: HwAccelBackend;
	fallbackChain: HwBackendStatus[];
}

export interface VideoEngineOptions {
	codec: VideoCodec;
	bitDepth10: boolean;
	crf: number | null;
	compressAudioOnRemux: boolean;
	stripMetadata: boolean;
	scaleHeight: number | null;
	useGpuFilters: boolean;
	extractFrame: boolean;
	frameTimestampSecs: number;
	customFfmpegPath: string;
	forceCpu: boolean;
}

export interface MetadataTagEntry {
	key: string;
	value: string;
	category: string;
	sensitive: boolean;
}

export interface MetadataSummary {
	path: string;
	hasGps: boolean;
	cameraMake: string | null;
	cameraModel: string | null;
	createDate: string | null;
	copyright: string | null;
	exifCount: number;
	iptcCount: number;
	xmpCount: number;
	tags: MetadataTagEntry[];
}

export interface MetadataTagOverride {
	key: string;
	value: string;
}

export interface PrivacyStripRequest {
	inputPath: string;
	outputPath: string;
	stripGpsOnly?: boolean;
	whitelistTags?: string[];
	overrides?: MetadataTagOverride[];
}

export interface PrivacyStripResult {
	inputPath: string;
	outputPath: string;
	inputBytes: number;
	outputBytes: number;
	removedTags: number;
	keptTags: string[];
	losslessApp1Surgery: boolean;
}

export interface ThumbnailResult {
	inputPath: string;
	dataUrl: string;
	width: number;
	height: number;
}

export interface SrcsetPackRequest {
	inputPath: string;
	outputDir: string;
	widths?: number[];
	formats?: string[];
	quality?: number;
	altText?: string;
	sizesAttr?: string;
}

export interface SrcsetVariantFile {
	format: string;
	width: number;
	outputPath: string;
	sizeBytes: number;
}

export interface SrcsetPackResult {
	inputPath: string;
	sourceWidth: number;
	sourceHeight: number;
	variants: SrcsetVariantFile[];
	pictureHtml: string;
}

export interface IconPackRequest {
	inputPath: string;
	outputDir: string;
	sizes?: number[];
}

export interface IconVariantFile {
	size: number;
	outputPath: string;
	sizeBytes: number;
}

export interface IconPackResult {
	inputPath: string;
	icons: IconVariantFile[];
	htmlLinks: string;
}

export interface ConversionPreset {
	id: string;
	name: string;
	category: CategoryId;
	targetFormat: string;
	compressionMode: CompressionMode;
	outputSuffix: string;
}

export interface AppPreferences {
	activeCategory: CategoryId;
	outputSuffix: string;
	defaultCompressionMode: CompressionMode;
	targetFormatByCategory: Record<CategoryId, string>;
	presets: ConversionPreset[];
}

export interface JobHistoryRecord {
	jobId: string;
	fileName: string;
	inputPath: string;
	outputPath: string;
	category: CategoryId;
	targetFormat: string;
	inputBytes: number;
	outputBytes: number;
	savedBytes: number;
	savedPercent: number;
	durationMs: number;
	status: 'completed' | 'failed' | 'cancelled';
	errorSummary?: string;
	completedAt: number;
}

export interface ThumbnailCacheRecord {
	cacheKey: string;
	inputPath: string;
	dataUrl: string;
	width: number;
	height: number;
	updatedAt: number;
}

export function formatJobError(error: JobError): string {
	switch (error.code) {
		case 'inputNotFound':
			return `File tidak ditemukan: ${error.path}`;
		case 'permissionDenied':
			return `Akses ditolak (${error.detail})`;
		case 'corruptOrUnreadable':
			return `File korup / tidak terbaca: ${error.detail}`;
		case 'diskFull':
			return `Penyimpanan penuh: ${error.detail}`;
		case 'unsupportedFormat':
			return `Format tidak didukung: ${error.format}`;
		case 'invalidConfiguration':
			return `Konfigurasi tidak valid: ${error.detail}`;
		case 'cancelled':
			return 'Dibatalkan oleh pengguna';
		case 'engineFailure':
			return `Engine error: ${error.detail}`;
		case 'io':
			return `I/O error: ${error.detail}`;
	}
}

export function formatBytes(bytes: number): string {
	const abs = Math.abs(bytes);
	if (abs < 1024) return `${bytes} B`;
	if (abs < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
	if (abs < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
	return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function formatEta(etaSecs: number): string {
	const clamped = Math.max(0, Math.round(etaSecs));
	const hrs = Math.floor(clamped / 3600);
	const mins = Math.floor((clamped % 3600) / 60);
	const secs = clamped % 60;
	const pad = (n: number) => String(n).padStart(2, '0');
	return hrs > 0 ? `${pad(hrs)}:${pad(mins)}:${pad(secs)}` : `${pad(mins)}:${pad(secs)}`;
}
