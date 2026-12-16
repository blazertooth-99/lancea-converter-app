<script lang="ts">
	import {
		FileEdit,
		Combine,
		Scissors,
		RotateCw,
		Lock,
		Unlock,
		Zap,
		ShieldCheck,
		AlertCircle,
		CheckCircle2
	} from 'lucide-svelte';
	import {
		deriveOutputPath,
		pdfDecryptFile,
		pdfEncryptFile,
		pdfLinearizeFile,
		pdfMergeFiles,
		pdfRotatePages,
		pdfSplitPages,
		pickInputFiles
	} from '$lib/ipc/converter';
	import {
		formatBytes,
		formatJobError,
		type JobError,
		type PdfCompressionOptions,
		type PdfToolkitOpResult,
		type PdfToolkitReport
	} from '$lib/types/job';

	interface Props {
		options: PdfCompressionOptions;
		toolkit: PdfToolkitReport | null;
		isDesktop: boolean;
		onChangeOptions: (next: PdfCompressionOptions) => void;
		onOpenEditor: (localPath: string) => void;
	}

	let { options, toolkit, isDesktop, onChangeOptions, onOpenEditor }: Props = $props();

	let pageRange = $state('1-3');
	let rotateDegrees = $state<90 | 180 | 270>(90);
	let userPassword = $state('');
	let ownerPassword = $state('');
	let busyOp = $state<string | null>(null);
	let opError = $state<string | null>(null);
	let opResult = $state<PdfToolkitOpResult | null>(null);

	async function handleLaunchEditor(): Promise<void> {
		opError = null;
		if (!isDesktop) {
			opError = 'Jalankan via `npm run tauri dev` untuk membuka file PDF lokal di Editor Offline.';
			return;
		}
		const files = await pickInputFiles(['pdf']);
		if (files.length > 0) {
			onOpenEditor(files[0]);
		}
	}

	async function runOp(name: string, fn: () => Promise<PdfToolkitOpResult>): Promise<void> {
		opError = null;
		opResult = null;
		if (!isDesktop) {
			opError = 'Jalankan via `npm run tauri dev` untuk menjalankan PDF Structure Toolkit (QPDF).';
			return;
		}
		busyOp = name;
		try {
			opResult = await fn();
		} catch (err) {
			opError =
				err && typeof err === 'object' && 'code' in err
					? formatJobError(err as JobError)
					: err instanceof Error
						? err.message
						: String(err);
		} finally {
			busyOp = null;
		}
	}

	async function handleMerge(): Promise<void> {
		const files = await pickInputFiles(['pdf']);
		if (files.length < 2) {
			if (files.length === 1) opError = 'Pilih minimal 2 file PDF untuk Merge.';
			return;
		}
		const out = deriveOutputPath(files[0], 'pdf', '_merged');
		await runOp('merge', () => pdfMergeFiles(files, out, options.customQpdfPath || null));
	}

	async function handleSplit(): Promise<void> {
		const files = await pickInputFiles(['pdf']);
		if (files.length === 0) return;
		const out = deriveOutputPath(files[0], 'pdf', '_split');
		await runOp('split', () =>
			pdfSplitPages(files[0], out, pageRange, options.customQpdfPath || null)
		);
	}

	async function handleRotate(): Promise<void> {
		const files = await pickInputFiles(['pdf']);
		if (files.length === 0) return;
		const out = deriveOutputPath(files[0], 'pdf', `_rot${rotateDegrees}`);
		await runOp('rotate', () =>
			pdfRotatePages(files[0], out, rotateDegrees, pageRange || '1-z', options.customQpdfPath || null)
		);
	}

	async function handleEncrypt(): Promise<void> {
		const files = await pickInputFiles(['pdf']);
		if (files.length === 0) return;
		const out = deriveOutputPath(files[0], 'pdf', '_aes256');
		await runOp('encrypt', () =>
			pdfEncryptFile(
				files[0],
				out,
				userPassword,
				ownerPassword || userPassword,
				options.customQpdfPath || null
			)
		);
	}

	async function handleDecrypt(): Promise<void> {
		const files = await pickInputFiles(['pdf']);
		if (files.length === 0) return;
		const out = deriveOutputPath(files[0], 'pdf', '_decrypted');
		await runOp('decrypt', () =>
			pdfDecryptFile(files[0], out, userPassword, options.customQpdfPath || null)
		);
	}

	async function handleLinearize(): Promise<void> {
		const files = await pickInputFiles(['pdf']);
		if (files.length === 0) return;
		const out = deriveOutputPath(files[0], 'pdf', '_fastweb');
		await runOp('linearize', () =>
			pdfLinearizeFile(files[0], out, options.customQpdfPath || null)
		);
	}
</script>

<section
	aria-label="Offline PDF Editor & Structure Toolkit"
	class="space-y-3 rounded-lg border border-zinc-800/90 bg-zinc-900/40 p-3.5 text-xs"
>
	<!-- Header: Editor Launcher + Sidecar Status -->
	<div class="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800/80 pb-2.5">
		<div class="flex flex-wrap items-center gap-2">
			<button
				type="button"
				onclick={() => void handleLaunchEditor()}
				class="inline-flex items-center gap-1.5 rounded-md border border-emerald-500/40 bg-emerald-600 px-3 py-1.5 text-xs font-medium text-zinc-950 transition-colors hover:bg-emerald-500"
			>
				<FileEdit class="h-3.5 w-3.5" />
				Buka Editor PDF Offline (EmbedPDF)
			</button>

			<span
				class="inline-flex items-center gap-1 rounded border border-zinc-800 bg-zinc-950 px-2 py-0.5 font-mono text-[10px] text-zinc-400"
			>
				<ShieldCheck class="h-3 w-3 text-emerald-400" />
				Font Lokal /fonts/ · Incremental Save
			</span>
		</div>

		{#if toolkit}
			<div class="flex items-center gap-1.5 font-mono text-[10px]">
				<span
					class="rounded border px-1.5 py-0.5 {toolkit.qpdfAvailable
						? 'border-emerald-500/35 bg-emerald-950/30 text-emerald-300'
						: 'border-zinc-800 bg-zinc-950 text-zinc-500'}"
				>
					QPDF: {toolkit.qpdfAvailable ? 'Siap' : 'Opsional'}
				</span>
				<span
					class="rounded border px-1.5 py-0.5 {toolkit.pdfcpuAvailable
						? 'border-emerald-500/35 bg-emerald-950/30 text-emerald-300'
						: 'border-zinc-800 bg-zinc-950 text-zinc-500'}"
				>
					pdfcpu: {toolkit.pdfcpuAvailable ? 'Siap' : 'Opsional'}
				</span>
			</div>
		{/if}
	</div>

	<!-- 2-Layer PDF Compression Settings -->
	<div class="flex flex-wrap items-center gap-4 text-zinc-300">
		<label class="inline-flex items-center gap-1.5 text-zinc-400">
			<span>Kompresi 2-Lapis DPI</span>
			<select
				aria-label="Target DPI downsampling gambar PDF"
				value={options.imageDpi}
				onchange={(e) =>
					onChangeOptions({ ...options, imageDpi: Number(e.currentTarget.value) })}
				class="rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 font-mono text-xs text-zinc-100 tabular-nums focus:border-emerald-500 focus:outline-none"
			>
				<option value={72}>72 DPI (Web Ringkas)</option>
				<option value={150}>150 DPI (Seimbang · Default)</option>
				<option value={300}>300 DPI (Cetak Tajam)</option>
			</select>
		</label>

		<label class="inline-flex cursor-pointer items-center gap-1.5">
			<input
				type="checkbox"
				checked={options.linearize}
				onchange={(e) =>
					onChangeOptions({ ...options, linearize: e.currentTarget.checked })}
				class="accent-emerald-500"
			/>
			<span>Linearize (Fast Web View)</span>
		</label>

		<span class="text-[11px] text-zinc-500">
			Guardrail aktif: file asli dipertahankan jika hasil ≥ ukuran awal.
		</span>
	</div>

	<!-- PDF Structure Toolkit Controls -->
	<div class="space-y-2 rounded-md border border-zinc-800 bg-zinc-950/70 p-2.5">
		<div class="flex flex-wrap items-center gap-2">
			<button
				type="button"
				disabled={busyOp !== null}
				onclick={() => void handleMerge()}
				class="inline-flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2 py-1 text-[11px] text-zinc-200 hover:bg-zinc-700 disabled:opacity-50"
			>
				<Combine class="h-3 w-3 text-emerald-400" />
				Merge PDF
			</button>

			<button
				type="button"
				disabled={busyOp !== null}
				onclick={() => void handleSplit()}
				class="inline-flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2 py-1 text-[11px] text-zinc-200 hover:bg-zinc-700 disabled:opacity-50"
			>
				<Scissors class="h-3 w-3 text-emerald-400" />
				Split Rentang
			</button>

			<button
				type="button"
				disabled={busyOp !== null}
				onclick={() => void handleRotate()}
				class="inline-flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2 py-1 text-[11px] text-zinc-200 hover:bg-zinc-700 disabled:opacity-50"
			>
				<RotateCw class="h-3 w-3 text-emerald-400" />
				Rotate {rotateDegrees}°
			</button>

			<button
				type="button"
				disabled={busyOp !== null}
				onclick={() => void handleEncrypt()}
				class="inline-flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2 py-1 text-[11px] text-zinc-200 hover:bg-zinc-700 disabled:opacity-50"
			>
				<Lock class="h-3 w-3 text-emerald-400" />
				Encrypt AES-256
			</button>

			<button
				type="button"
				disabled={busyOp !== null}
				onclick={() => void handleDecrypt()}
				class="inline-flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2 py-1 text-[11px] text-zinc-200 hover:bg-zinc-700 disabled:opacity-50"
			>
				<Unlock class="h-3 w-3 text-emerald-400" />
				Decrypt
			</button>

			<button
				type="button"
				disabled={busyOp !== null}
				onclick={() => void handleLinearize()}
				class="inline-flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2 py-1 text-[11px] text-zinc-200 hover:bg-zinc-700 disabled:opacity-50"
			>
				<Zap class="h-3 w-3 text-emerald-400" />
				Linearize
			</button>
		</div>

		<div class="flex flex-wrap items-center gap-3 pt-1 text-[11px] text-zinc-400">
			<label class="inline-flex items-center gap-1.5">
				<span>Halaman</span>
				<input
					type="text"
					bind:value={pageRange}
					placeholder="1-3,5 atau 1-z"
					class="w-28 rounded border border-zinc-800 bg-zinc-900 px-2 py-0.5 font-mono text-[11px] text-zinc-200 focus:border-emerald-500 focus:outline-none"
				/>
			</label>

			<label class="inline-flex items-center gap-1.5">
				<span>Sudut</span>
				<select
					aria-label="Sudut rotasi PDF"
					bind:value={rotateDegrees}
					class="rounded border border-zinc-800 bg-zinc-900 px-1.5 py-0.5 font-mono text-[11px] text-zinc-200 focus:border-emerald-500 focus:outline-none"
				>
					<option value={90}>90°</option>
					<option value={180}>180°</option>
					<option value={270}>270°</option>
				</select>
			</label>

			<label class="inline-flex items-center gap-1.5">
				<span>Password</span>
				<input
					type="password"
					bind:value={userPassword}
					placeholder="User / Decrypt"
					class="w-32 rounded border border-zinc-800 bg-zinc-900 px-2 py-0.5 font-mono text-[11px] text-zinc-200 focus:border-emerald-500 focus:outline-none"
				/>
			</label>

			<label class="inline-flex items-center gap-1.5">
				<span>Owner PW</span>
				<input
					type="password"
					bind:value={ownerPassword}
					placeholder="Opsional"
					class="w-28 rounded border border-zinc-800 bg-zinc-900 px-2 py-0.5 font-mono text-[11px] text-zinc-200 focus:border-emerald-500 focus:outline-none"
				/>
			</label>
		</div>
	</div>

	{#if opError}
		<div
			class="flex items-center gap-2 rounded border border-red-500/30 bg-red-950/30 px-2.5 py-1.5 text-[11px] text-red-300"
		>
			<AlertCircle class="h-3.5 w-3.5 shrink-0" />
			<span>{opError}</span>
		</div>
	{/if}

	{#if opResult}
		<div
			class="flex items-center gap-2 rounded border border-emerald-500/30 bg-emerald-950/30 px-2.5 py-1.5 font-mono text-[11px] text-emerald-300"
		>
			<CheckCircle2 class="h-3.5 w-3.5 shrink-0" />
			<span>
				{opResult.operation.toUpperCase()} selesai · {formatBytes(opResult.outputBytes)} ({opResult.durationMs} ms)
			</span>
		</div>
	{/if}
</section>
