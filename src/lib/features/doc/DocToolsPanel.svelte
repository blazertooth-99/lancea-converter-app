<script lang="ts">
	import { onMount } from 'svelte';
	import { ScanText, Table2, AlertTriangle, AlertCircle, CheckCircle2 } from 'lucide-svelte';
	import {
		deriveOutputPath,
		extractTablesFromPdf,
		getDocEnvironment,
		getOcrEnvironment,
		pickInputFiles,
		runOcr
	} from '$lib/ipc/converter';
	import {
		formatBytes,
		formatJobError,
		type DocEnvironmentStatus,
		type JobError,
		type OcrEngineKind,
		type OcrEnvironmentStatus,
		type OcrOutputFormat,
		type OcrResult,
		type TableExtractorBackend,
		type TableExtractResult
	} from '$lib/types/job';

	interface Props {
		isDesktop: boolean;
	}

	let { isDesktop }: Props = $props();

	let docEnv = $state<DocEnvironmentStatus | null>(null);
	let ocrEnv = $state<OcrEnvironmentStatus | null>(null);

	let ocrEngine = $state<OcrEngineKind>('tesseract');
	let ocrFormat = $state<OcrOutputFormat>('searchablePdf');
	let ocrLanguages = $state('ind+eng');
	let ocrResult = $state<OcrResult | null>(null);

	let tableBackend = $state<TableExtractorBackend>('pdfplumber');
	let tableFormat = $state<'xlsx' | 'csv'>('xlsx');
	let tableResult = $state<TableExtractResult | null>(null);

	let busyTool = $state<'ocr' | 'table' | null>(null);
	let errorMsg = $state<string | null>(null);

	onMount(() => {
		if (!isDesktop) return;
		void Promise.all([
			getDocEnvironment().catch(() => null),
			getOcrEnvironment().catch(() => null)
		]).then(([d, o]) => {
			docEnv = d;
			ocrEnv = o;
		});
	});

	async function handleRunOcr(): Promise<void> {
		errorMsg = null;
		ocrResult = null;
		if (!isDesktop) {
			errorMsg = 'Jalankan via `npm run tauri dev` untuk menjalankan Dual Offline OCR lokal.';
			return;
		}
		const files = await pickInputFiles(['png', 'jpg', 'jpeg', 'tiff', 'tif', 'webp', 'bmp', 'pdf']);
		if (files.length === 0) return;

		const ext = ocrFormat === 'searchablePdf' ? 'pdf' : ocrFormat === 'md' ? 'md' : 'txt';
		const outputPath = deriveOutputPath(files[0], ext, '_ocr');

		busyTool = 'ocr';
		try {
			ocrResult = await runOcr({
				inputPath: files[0],
				outputPath,
				engine: ocrEngine,
				outputFormat: ocrFormat,
				languages: ocrLanguages
			});
		} catch (err) {
			errorMsg = formatUnknownError(err);
		} finally {
			busyTool = null;
		}
	}

	async function handleExtractTables(): Promise<void> {
		errorMsg = null;
		tableResult = null;
		if (!isDesktop) {
			errorMsg = 'Jalankan via `npm run tauri dev` untuk ekstraksi tabel PDF -> XLSX/CSV.';
			return;
		}
		const files = await pickInputFiles(['pdf']);
		if (files.length === 0) return;

		const outputPath = deriveOutputPath(files[0], tableFormat, '_tables');

		busyTool = 'table';
		try {
			tableResult = await extractTablesFromPdf({
				inputPath: files[0],
				outputPath,
				format: tableFormat,
				backend: tableBackend
			});
		} catch (err) {
			errorMsg = formatUnknownError(err);
		} finally {
			busyTool = null;
		}
	}

	function formatUnknownError(err: unknown): string {
		if (err && typeof err === 'object' && 'code' in err) {
			return formatJobError(err as JobError);
		}
		return err instanceof Error ? err.message : String(err);
	}
</script>

<section
	aria-label="Office, Typst, Offline OCR & Table Extractor"
	class="space-y-3 rounded-lg border border-zinc-800/90 bg-zinc-900/40 p-3.5"
>
	<!-- Gentle Metric-Compatible Font Warning -->
	{#if docEnv?.fonts.warning}
		<div
			class="flex items-start gap-2 rounded border border-amber-500/30 bg-amber-950/25 px-2.5 py-2 text-[11px] text-amber-200"
		>
			<AlertTriangle class="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-400" />
			<span>{docEnv.fonts.warning}</span>
		</div>
	{/if}

	<!-- Runtime Capability Badges -->
	{#if docEnv || ocrEnv}
		<div class="flex flex-wrap items-center gap-2 font-mono text-[10px]">
			<span
				class="rounded border px-2 py-0.5 {docEnv?.libreofficePath
					? 'border-emerald-500/30 bg-emerald-950/30 text-emerald-300'
					: 'border-zinc-800 bg-zinc-950 text-zinc-500'}"
			>
				LibreOffice: {docEnv?.libreofficePath ? 'Siap' : 'Tidak terdeteksi'}
			</span>
			<span
				class="rounded border px-2 py-0.5 {docEnv?.typstPath
					? 'border-emerald-500/30 bg-emerald-950/30 text-emerald-300'
					: 'border-zinc-800 bg-zinc-950 text-zinc-500'}"
			>
				Typst (MD→PDF): {docEnv?.typstPath ? 'Siap' : 'Opsional'}
			</span>
			<span
				class="rounded border px-2 py-0.5 {ocrEnv?.tesseractPath
					? 'border-emerald-500/30 bg-emerald-950/30 text-emerald-300'
					: 'border-zinc-800 bg-zinc-950 text-zinc-500'}"
			>
				Tesseract: {ocrEnv?.tesseractPath ? 'Siap' : 'Tidak terdeteksi'}
			</span>
			<span
				class="rounded border px-2 py-0.5 {ocrEnv?.rapidocrModelsPresent
					? 'border-emerald-500/30 bg-emerald-950/30 text-emerald-300'
					: 'border-zinc-800 bg-zinc-950 text-zinc-500'}"
			>
				RapidOCR (ort): {ocrEnv?.rapidocrModelsPresent ? 'Model Siap' : 'Model belum diunduh'}
			</span>
		</div>
	{/if}

	<!-- Dual Offline OCR & PDF Table Extractor Controls -->
	<div class="grid gap-3 md:grid-cols-2">
		<!-- Dual Offline OCR -->
		<div class="space-y-2 rounded-md border border-zinc-800 bg-zinc-950/70 p-3">
			<div class="flex items-center justify-between">
				<div class="flex items-center gap-1.5 text-xs font-medium text-zinc-200">
					<ScanText class="h-3.5 w-3.5 text-emerald-400" />
					<span>Dual Offline OCR</span>
				</div>
				<button
					type="button"
					disabled={busyTool !== null}
					onclick={() => void handleRunOcr()}
					class="rounded border border-zinc-700 bg-zinc-800 px-2.5 py-1 text-[11px] font-medium text-zinc-100 hover:bg-zinc-700 disabled:opacity-50"
				>
					{busyTool === 'ocr' ? 'Memindai...' : 'Pilih File & OCR'}
				</button>
			</div>

			<div class="flex flex-wrap items-center gap-2 text-[11px] text-zinc-400">
				<select
					aria-label="Pilih mesin OCR"
					bind:value={ocrEngine}
					class="rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-xs text-zinc-100 focus:border-emerald-500 focus:outline-none"
				>
					<option value="tesseract">Tesseract (Scan Bersih · ID/EN)</option>
					<option value="rapidOcr">RapidOCR via ort (Noise / Low-Res)</option>
				</select>

				<select
					aria-label="Format output OCR"
					bind:value={ocrFormat}
					class="rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-xs text-zinc-100 focus:border-emerald-500 focus:outline-none"
				>
					<option value="searchablePdf">Searchable PDF</option>
					<option value="txt">Plain Text (.txt)</option>
					<option value="md">Markdown (.md)</option>
				</select>

				{#if ocrEngine === 'tesseract'}
					<select
						aria-label="Bahasa Tesseract OCR"
						bind:value={ocrLanguages}
						class="rounded border border-zinc-700 bg-zinc-900 px-2 py-1 font-mono text-[11px] text-zinc-100 focus:border-emerald-500 focus:outline-none"
					>
						<option value="ind+eng">ind+eng</option>
						<option value="ind">ind</option>
						<option value="eng">eng</option>
					</select>
				{/if}
			</div>
		</div>

		<!-- Optional PDF Table Extractor Sidecar (MIT) -->
		<div class="space-y-2 rounded-md border border-zinc-800 bg-zinc-950/70 p-3">
			<div class="flex items-center justify-between">
				<div class="flex items-center gap-1.5 text-xs font-medium text-zinc-200">
					<Table2 class="h-3.5 w-3.5 text-emerald-400" />
					<span>Ekstraktor Tabel PDF (Sidecar MIT)</span>
				</div>
				<button
					type="button"
					disabled={busyTool !== null}
					onclick={() => void handleExtractTables()}
					class="rounded border border-zinc-700 bg-zinc-800 px-2.5 py-1 text-[11px] font-medium text-zinc-100 hover:bg-zinc-700 disabled:opacity-50"
				>
					{busyTool === 'table' ? 'Mengekstrak...' : 'Ekstrak Tabel PDF'}
				</button>
			</div>

			<div class="flex flex-wrap items-center gap-2 text-[11px] text-zinc-400">
				<select
					aria-label="Backend ekstraktor tabel"
					bind:value={tableBackend}
					class="rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-xs text-zinc-100 focus:border-emerald-500 focus:outline-none"
				>
					<option value="pdfplumber">pdfplumber (MIT)</option>
					<option value="docling">Docling (MIT)</option>
				</select>

				<select
					aria-label="Format output tabel"
					bind:value={tableFormat}
					class="rounded border border-zinc-700 bg-zinc-900 px-2 py-1 font-mono text-xs text-zinc-100 uppercase focus:border-emerald-500 focus:outline-none"
				>
					<option value="xlsx">XLSX</option>
					<option value="csv">CSV</option>
				</select>
			</div>
		</div>
	</div>

	{#if errorMsg}
		<div
			class="flex items-center gap-2 rounded border border-red-500/30 bg-red-950/30 px-2.5 py-1.5 text-[11px] text-red-300"
		>
			<AlertCircle class="h-3.5 w-3.5 shrink-0" />
			<span>{errorMsg}</span>
		</div>
	{/if}

	{#if ocrResult}
		<div class="space-y-1.5 rounded-md border border-emerald-500/30 bg-emerald-950/20 p-2.5 text-xs">
			<div class="flex items-center gap-1.5 font-medium text-emerald-300">
				<CheckCircle2 class="h-3.5 w-3.5" />
				<span>
					OCR Selesai ({ocrResult.engine}) · {formatBytes(ocrResult.outputBytes)} · {ocrResult.durationMs}ms
				</span>
			</div>
			{#if ocrResult.previewText}
				<pre
					class="max-h-28 overflow-auto rounded border border-zinc-800 bg-zinc-950/80 p-2 font-mono text-[11px] whitespace-pre-wrap text-zinc-300">{ocrResult.previewText}</pre>
			{/if}
		</div>
	{/if}

	{#if tableResult}
		<div
			class="flex items-center gap-2 rounded border border-emerald-500/30 bg-emerald-950/25 px-2.5 py-1.5 font-mono text-[11px] text-emerald-300"
		>
			<CheckCircle2 class="h-3.5 w-3.5 shrink-0" />
			<span>
				Tabel PDF berhasil diekstrak ({tableResult.backend} → {tableResult.format.toUpperCase()},
				{formatBytes(tableResult.outputBytes)})
			</span>
		</div>
	{/if}
</section>
