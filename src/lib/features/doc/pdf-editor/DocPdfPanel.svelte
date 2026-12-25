<script lang="ts">
	import {
		FileEdit,
		Combine,
		Scissors,
		RotateCw,
		Lock,
		Unlock,
		Zap,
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

<div aria-label="Editor PDF & Toolkit Struktur" class="space-y-3.5 text-xs">
	<!-- Top Row: Editor Launcher + Compression Settings -->
	<div class="flex flex-wrap items-center justify-between gap-3">
		<div class="flex flex-wrap items-center gap-3.5 text-ink-secondary">
			<button
				type="button"
				onclick={() => void handleLaunchEditor()}
				class="inline-flex items-center gap-1.5 rounded-lg bg-accent px-3 py-1.5 text-xs font-medium text-accent-ink transition-colors hover:bg-accent-hover"
			>
				<FileEdit class="h-3.5 w-3.5" />
				Buka Editor PDF Offline
			</button>

			<label class="inline-flex items-center gap-2">
				<span class="text-ink-muted">DPI Gambar</span>
				<select
					aria-label="Target DPI downsampling gambar PDF"
					value={options.imageDpi}
					onchange={(e) =>
						onChangeOptions({ ...options, imageDpi: Number(e.currentTarget.value) })}
					class="rounded-md border border-line-strong bg-canvas px-2 py-1 font-mono text-xs text-ink tabular-nums focus:border-accent focus:outline-none"
				>
					<option value={72}>72 DPI (Ringkas)</option>
					<option value={150}>150 DPI (Seimbang)</option>
					<option value={300}>300 DPI (Cetak)</option>
				</select>
			</label>

			<label class="inline-flex cursor-pointer items-center gap-1.5">
				<input
					type="checkbox"
					checked={options.linearize}
					onchange={(e) =>
						onChangeOptions({ ...options, linearize: e.currentTarget.checked })}
				/>
				<span>Fast Web View</span>
			</label>
		</div>

		{#if toolkit}
			<div class="flex items-center gap-1.5 font-mono text-[10px]">
				<span
					class="rounded-md px-2 py-0.5 {toolkit.qpdfAvailable
						? 'bg-success-soft text-success'
						: 'bg-surface-subtle text-ink-muted'}"
				>
					QPDF: {toolkit.qpdfAvailable ? 'Siap' : 'Opsional'}
				</span>
				<span
					class="rounded-md px-2 py-0.5 {toolkit.pdfcpuAvailable
						? 'bg-success-soft text-success'
						: 'bg-surface-subtle text-ink-muted'}"
				>
					pdfcpu: {toolkit.pdfcpuAvailable ? 'Siap' : 'Opsional'}
				</span>
			</div>
		{/if}
	</div>

	<!-- PDF Structure Toolkit Controls -->
	<div class="space-y-2.5 border-t border-line pt-3">
		<div class="flex flex-wrap items-center gap-1.5">
			<button
				type="button"
				disabled={busyOp !== null}
				onclick={() => void handleMerge()}
				class="inline-flex items-center gap-1.5 rounded-lg border border-line-strong bg-canvas px-2.5 py-1 text-[11px] font-medium text-ink transition-colors hover:bg-surface-subtle disabled:opacity-50"
			>
				<Combine class="h-3 w-3 text-accent" />
				Merge PDF
			</button>

			<button
				type="button"
				disabled={busyOp !== null}
				onclick={() => void handleSplit()}
				class="inline-flex items-center gap-1.5 rounded-lg border border-line-strong bg-canvas px-2.5 py-1 text-[11px] font-medium text-ink transition-colors hover:bg-surface-subtle disabled:opacity-50"
			>
				<Scissors class="h-3 w-3 text-accent" />
				Split Rentang
			</button>

			<button
				type="button"
				disabled={busyOp !== null}
				onclick={() => void handleRotate()}
				class="inline-flex items-center gap-1.5 rounded-lg border border-line-strong bg-canvas px-2.5 py-1 text-[11px] font-medium text-ink transition-colors hover:bg-surface-subtle disabled:opacity-50"
			>
				<RotateCw class="h-3 w-3 text-accent" />
				Rotate {rotateDegrees}°
			</button>

			<button
				type="button"
				disabled={busyOp !== null}
				onclick={() => void handleEncrypt()}
				class="inline-flex items-center gap-1.5 rounded-lg border border-line-strong bg-canvas px-2.5 py-1 text-[11px] font-medium text-ink transition-colors hover:bg-surface-subtle disabled:opacity-50"
			>
				<Lock class="h-3 w-3 text-accent" />
				Encrypt AES-256
			</button>

			<button
				type="button"
				disabled={busyOp !== null}
				onclick={() => void handleDecrypt()}
				class="inline-flex items-center gap-1.5 rounded-lg border border-line-strong bg-canvas px-2.5 py-1 text-[11px] font-medium text-ink transition-colors hover:bg-surface-subtle disabled:opacity-50"
			>
				<Unlock class="h-3 w-3 text-accent" />
				Decrypt
			</button>

			<button
				type="button"
				disabled={busyOp !== null}
				onclick={() => void handleLinearize()}
				class="inline-flex items-center gap-1.5 rounded-lg border border-line-strong bg-canvas px-2.5 py-1 text-[11px] font-medium text-ink transition-colors hover:bg-surface-subtle disabled:opacity-50"
			>
				<Zap class="h-3 w-3 text-accent" />
				Linearize
			</button>
		</div>

		<div class="flex flex-wrap items-center gap-3 text-[11px] text-ink-muted">
			<label class="inline-flex items-center gap-1.5">
				<span>Halaman</span>
				<input
					type="text"
					bind:value={pageRange}
					placeholder="1-3,5 atau 1-z"
					class="w-28 rounded-md border border-line bg-canvas px-2 py-1 font-mono text-[11px] text-ink focus:border-accent focus:outline-none"
				/>
			</label>

			<label class="inline-flex items-center gap-1.5">
				<span>Sudut</span>
				<select
					aria-label="Sudut rotasi PDF"
					bind:value={rotateDegrees}
					class="rounded-md border border-line bg-canvas px-2 py-1 font-mono text-[11px] text-ink focus:border-accent focus:outline-none"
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
					class="w-32 rounded-md border border-line bg-canvas px-2 py-1 font-mono text-[11px] text-ink focus:border-accent focus:outline-none"
				/>
			</label>

			<label class="inline-flex items-center gap-1.5">
				<span>Owner PW</span>
				<input
					type="password"
					bind:value={ownerPassword}
					placeholder="Opsional"
					class="w-28 rounded-md border border-line bg-canvas px-2 py-1 font-mono text-[11px] text-ink focus:border-accent focus:outline-none"
				/>
			</label>
		</div>
	</div>

	{#if opError}
		<div class="flex items-center gap-2 rounded-lg bg-danger-soft px-3 py-2 text-[11px] text-danger">
			<AlertCircle class="h-3.5 w-3.5 shrink-0" />
			<span>{opError}</span>
		</div>
	{/if}

	{#if opResult}
		<div
			class="flex items-center gap-2 rounded-lg bg-success-soft px-3 py-2 font-mono text-[11px] text-success tabular-nums"
		>
			<CheckCircle2 class="h-3.5 w-3.5 shrink-0" />
			<span>
				{opResult.operation.toUpperCase()} selesai · {formatBytes(opResult.outputBytes)} ({opResult.durationMs} ms)
			</span>
		</div>
	{/if}
</div>
