import { Channel, invoke, isTauri } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import type {
	AiModelStatus,
	AiRuntimeReport,
	DocEnvironmentStatus,
	FileProbe,
	IconPackRequest,
	IconPackResult,
	JobError,
	JobProgressEvent,
	JobRequest,
	MetadataSummary,
	ModelDownloadEvent,
	OcrEnvironmentStatus,
	OcrRequest,
	OcrResult,
	PdfToolkitOpResult,
	PdfToolkitReport,
	PoolStats,
	PrivacyStripRequest,
	PrivacyStripResult,
	SmartCanvasRequest,
	SmartCanvasResult,
	SrcsetPackRequest,
	SrcsetPackResult,
	TableExtractRequest,
	TableExtractResult,
	ThumbnailResult,
	VideoHardwareReport,
	WatchRule,
	WatchRuleStatus
} from '$lib/types/job';

export function isDesktopRuntime(): boolean {
	return isTauri();
}

export async function pickInputFiles(extensions: string[]): Promise<string[]> {
	if (!isTauri()) {
		return [];
	}

	const selected = await open({
		multiple: true,
		directory: false,
		filters:
			extensions.length > 0
				? [
						{
							name: 'Supported Files',
							extensions
						}
					]
				: undefined
	});

	if (!selected) return [];
	return Array.isArray(selected) ? selected : [selected];
}

export async function inspectFiles(paths: string[]): Promise<FileProbe[]> {
	if (!isTauri()) {
		return paths.map((path) => ({
			path,
			fileName: path.split(/[\\/]/).pop() ?? path,
			extension: (path.split('.').pop() ?? '').toLowerCase(),
			sizeBytes: 0,
			readable: false,
			error: {
				code: 'engineFailure',
				detail: 'Tauri desktop runtime is required to inspect local disk files.'
			}
		}));
	}

	return invoke<FileProbe[]>('inspect_files', { paths });
}

export async function submitJob(
	request: JobRequest,
	onEvent: (event: JobProgressEvent) => void
): Promise<string> {
	if (!isTauri()) {
		const error: JobError = {
			code: 'engineFailure',
			detail: 'Tauri desktop runtime is required to execute local file conversions.'
		};
		onEvent({ event: 'failed', data: { jobId: request.jobId, error } });
		throw error;
	}

	const channel = new Channel<JobProgressEvent>();
	channel.onmessage = onEvent;

	return invoke<string>('submit_job', {
		request,
		onEvent: channel
	});
}

export async function cancelJob(jobId: string): Promise<boolean> {
	if (!isTauri()) return false;
	return invoke<boolean>('cancel_job', { jobId });
}

export async function cancelAllJobs(): Promise<number> {
	if (!isTauri()) return 0;
	return invoke<number>('cancel_all_jobs');
}

export async function getPoolStats(): Promise<PoolStats | null> {
	if (!isTauri()) return null;
	return invoke<PoolStats>('get_pool_stats');
}

export async function pickOutputDirectory(): Promise<string | null> {
	if (!isTauri()) return null;
	const selected = await open({
		directory: true,
		multiple: false
	});
	return typeof selected === 'string' ? selected : null;
}

export async function generateThumbnail(
	inputPath: string,
	maxSize = 160
): Promise<ThumbnailResult | null> {
	if (!isTauri()) return null;
	return invoke<ThumbnailResult>('generate_thumbnail', { inputPath, maxSize });
}

export async function generateSrcsetPack(
	request: SrcsetPackRequest
): Promise<SrcsetPackResult> {
	if (!isTauri()) {
		throw {
			code: 'engineFailure',
			detail: 'Tauri desktop runtime is required to generate responsive srcset packs.'
		} satisfies JobError;
	}
	return invoke<SrcsetPackResult>('generate_srcset_pack', { request });
}

export async function generateWebIconPack(request: IconPackRequest): Promise<IconPackResult> {
	if (!isTauri()) {
		throw {
			code: 'engineFailure',
			detail: 'Tauri desktop runtime is required to generate web icon packs.'
		} satisfies JobError;
	}
	return invoke<IconPackResult>('generate_web_icon_pack', { request });
}

/**
 * Builds a local image preview URL served by Tauri's custom async URI protocol
 * (`lancea-preview://`) without transferring raw bytes through `invoke()`.
 */
export function buildPreviewUrl(localPath: string, mode: 'full' | 'thumb' = 'full'): string {
	const encoded = encodeURIComponent(localPath);
	const isWindows =
		typeof navigator !== 'undefined' && /windows/i.test(navigator.userAgent);
	const base = isWindows
		? 'http://lancea-preview.localhost/file'
		: 'lancea-preview://localhost/file';
	return `${base}?path=${encoded}&mode=${mode}`;
}

export async function inspectMetadata(inputPath: string): Promise<MetadataSummary> {
	if (!isTauri()) {
		throw {
			code: 'engineFailure',
			detail: 'Tauri desktop runtime is required to inspect EXIF/IPTC/XMP metadata.'
		} satisfies JobError;
	}
	return invoke<MetadataSummary>('inspect_metadata', { inputPath });
}

export async function stripMetadataPrivacy(
	request: PrivacyStripRequest
): Promise<PrivacyStripResult> {
	if (!isTauri()) {
		throw {
			code: 'engineFailure',
			detail: 'Tauri desktop runtime is required to strip image metadata.'
		} satisfies JobError;
	}
	return invoke<PrivacyStripResult>('strip_metadata_privacy', { request });
}

export async function probeVideoHardware(
	customFfmpegPath?: string | null,
	forceRefresh = false
): Promise<VideoHardwareReport | null> {
	if (!isTauri()) return null;
	return invoke<VideoHardwareReport>('probe_video_hardware', {
		customFfmpegPath: customFfmpegPath && customFfmpegPath.trim().length > 0 ? customFfmpegPath.trim() : null,
		forceRefresh
	});
}

export async function listAiModels(): Promise<AiModelStatus[]> {
	if (!isTauri()) return [];
	return invoke<AiModelStatus[]>('list_ai_models');
}

export async function downloadAiModel(
	modelId: string,
	onEvent: (event: ModelDownloadEvent) => void
): Promise<AiModelStatus> {
	if (!isTauri()) {
		throw {
			code: 'engineFailure',
			detail: 'Tauri desktop runtime is required to download and verify offline ONNX models.'
		} satisfies JobError;
	}
	const channel = new Channel<ModelDownloadEvent>();
	channel.onmessage = onEvent;
	return invoke<AiModelStatus>('download_ai_model', { modelId, onEvent: channel });
}

export async function deleteAiModel(modelId: string): Promise<boolean> {
	if (!isTauri()) return false;
	return invoke<boolean>('delete_ai_model', { modelId });
}

export async function getAiRuntimeInfo(
	customUpscalerPath?: string | null
): Promise<AiRuntimeReport | null> {
	if (!isTauri()) return null;
	return invoke<AiRuntimeReport>('get_ai_runtime_info', {
		customUpscalerPath:
			customUpscalerPath && customUpscalerPath.trim().length > 0
				? customUpscalerPath.trim()
				: null
	});
}

export async function applySmartCanvas(request: SmartCanvasRequest): Promise<SmartCanvasResult> {
	if (!isTauri()) {
		throw {
			code: 'engineFailure',
			detail: 'Tauri desktop runtime is required to export Smart Canvas.'
		} satisfies JobError;
	}
	return invoke<SmartCanvasResult>('apply_smart_canvas', { request });
}

export async function probePdfToolkit(
	customQpdfPath?: string | null,
	customPdfcpuPath?: string | null
): Promise<PdfToolkitReport | null> {
	if (!isTauri()) return null;
	return invoke<PdfToolkitReport>('probe_pdf_toolkit', {
		customQpdfPath: customQpdfPath?.trim() || null,
		customPdfcpuPath: customPdfcpuPath?.trim() || null
	});
}

export async function pdfMergeFiles(
	inputPaths: string[],
	outputPath: string,
	customQpdfPath?: string | null
): Promise<PdfToolkitOpResult> {
	return invoke<PdfToolkitOpResult>('pdf_merge_files', {
		request: { inputPaths, outputPath, customQpdfPath: customQpdfPath?.trim() || null }
	});
}

export async function pdfSplitPages(
	inputPath: string,
	outputPath: string,
	pageRange: string,
	customQpdfPath?: string | null
): Promise<PdfToolkitOpResult> {
	return invoke<PdfToolkitOpResult>('pdf_split_pages', {
		request: { inputPath, outputPath, pageRange, customQpdfPath: customQpdfPath?.trim() || null }
	});
}

export async function pdfRotatePages(
	inputPath: string,
	outputPath: string,
	degrees: 90 | 180 | 270,
	pageRange: string,
	customQpdfPath?: string | null
): Promise<PdfToolkitOpResult> {
	return invoke<PdfToolkitOpResult>('pdf_rotate_pages', {
		request: {
			inputPath,
			outputPath,
			degrees,
			pageRange,
			customQpdfPath: customQpdfPath?.trim() || null
		}
	});
}

export async function pdfEncryptFile(
	inputPath: string,
	outputPath: string,
	userPassword: string,
	ownerPassword: string,
	customQpdfPath?: string | null
): Promise<PdfToolkitOpResult> {
	return invoke<PdfToolkitOpResult>('pdf_encrypt_file', {
		request: {
			inputPath,
			outputPath,
			userPassword,
			ownerPassword,
			customQpdfPath: customQpdfPath?.trim() || null
		}
	});
}

export async function pdfDecryptFile(
	inputPath: string,
	outputPath: string,
	password: string,
	customQpdfPath?: string | null
): Promise<PdfToolkitOpResult> {
	return invoke<PdfToolkitOpResult>('pdf_decrypt_file', {
		request: { inputPath, outputPath, password, customQpdfPath: customQpdfPath?.trim() || null }
	});
}

export async function pdfLinearizeFile(
	inputPath: string,
	outputPath: string,
	customQpdfPath?: string | null
): Promise<PdfToolkitOpResult> {
	return invoke<PdfToolkitOpResult>('pdf_linearize_file', {
		request: { inputPath, outputPath, customQpdfPath: customQpdfPath?.trim() || null }
	});
}

export async function getDocEnvironment(
	portableLibreofficePath?: string
): Promise<DocEnvironmentStatus | null> {
	if (!isTauri()) return null;
	return invoke<DocEnvironmentStatus>('get_doc_environment', {
		portableLibreofficePath: portableLibreofficePath ?? null
	});
}

export async function getOcrEnvironment(
	rapidocrModelDir?: string
): Promise<OcrEnvironmentStatus | null> {
	if (!isTauri()) return null;
	return invoke<OcrEnvironmentStatus>('get_ocr_environment', {
		rapidocrModelDir: rapidocrModelDir ?? null
	});
}

export async function runOcr(request: OcrRequest): Promise<OcrResult> {
	if (!isTauri()) {
		throw {
			code: 'engineFailure',
			detail: 'Tauri desktop runtime is required to run offline OCR.'
		} satisfies JobError;
	}
	return invoke<OcrResult>('run_ocr', { request });
}

export async function extractTablesFromPdf(
	request: TableExtractRequest
): Promise<TableExtractResult> {
	if (!isTauri()) {
		throw {
			code: 'engineFailure',
			detail: 'Tauri desktop runtime is required to extract PDF tables.'
		} satisfies JobError;
	}
	return invoke<TableExtractResult>('extract_tables_from_pdf', { request });
}

export async function startWatchFolder(rule: WatchRule): Promise<WatchRuleStatus> {
	if (!isTauri()) {
		throw {
			code: 'engineFailure',
			detail: 'Tauri desktop runtime is required to watch local folders.'
		} satisfies JobError;
	}
	return invoke<WatchRuleStatus>('start_watch_folder', { rule });
}

export async function stopWatchFolder(ruleId: string): Promise<boolean> {
	if (!isTauri()) return false;
	return invoke<boolean>('stop_watch_folder', { ruleId });
}

export async function listWatchFolders(): Promise<WatchRuleStatus[]> {
	if (!isTauri()) return [];
	return invoke<WatchRuleStatus[]>('list_watch_folders');
}

export async function takeOpenWithFiles(): Promise<string[]> {
	if (!isTauri()) return [];
	return invoke<string[]>('take_open_with_files');
}

export function deriveOutputPath(
	inputPath: string,
	targetFormat: string,
	suffix = '_lancea'
): string {
	const sep = inputPath.includes('\\') ? '\\' : '/';
	const lastSep = Math.max(inputPath.lastIndexOf('/'), inputPath.lastIndexOf('\\'));
	const dir = lastSep >= 0 ? inputPath.slice(0, lastSep) : '';
	const fileName = lastSep >= 0 ? inputPath.slice(lastSep + 1) : inputPath;
	const dotIdx = fileName.lastIndexOf('.');
	const stem = dotIdx > 0 ? fileName.slice(0, dotIdx) : fileName;
	const cleanExt = targetFormat.replace(/^\./, '').toLowerCase();
	const outName = `${stem}${suffix}.${cleanExt}`;
	return dir ? `${dir}${sep}${outName}` : outName;
}
