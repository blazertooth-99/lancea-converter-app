<script lang="ts">
	import { ShieldCheck, ShieldAlert, Search, Eraser, AlertCircle } from 'lucide-svelte';
	import {
		deriveOutputPath,
		inspectMetadata,
		pickInputFiles,
		stripMetadataPrivacy
	} from '$lib/ipc/converter';
	import {
		formatBytes,
		formatJobError,
		type IccColorSpace,
		type JobError,
		type MetadataSummary,
		type PhotoRawOptions,
		type PrivacyStripResult,
		type WhiteBalanceMode
	} from '$lib/types/job';

	interface Props {
		options: PhotoRawOptions;
		isDesktop: boolean;
		onChangeOptions: (next: PhotoRawOptions) => void;
	}

	let { options, isDesktop, onChangeOptions }: Props = $props();

	let inspected = $state<MetadataSummary | null>(null);
	let stripResult = $state<PrivacyStripResult | null>(null);
	let stripGpsOnly = $state(false);
	let keepCopyright = $state(true);
	let keepCreateDate = $state(true);
	let busy = $state(false);
	let errorMsg = $state<string | null>(null);

	async function handleInspectFile(): Promise<void> {
		errorMsg = null;
		stripResult = null;
		if (!isDesktop) {
			errorMsg = 'Jalankan via `npm run tauri dev` untuk membaca EXIF/GPS/IPTC/XMP via Exiv2.';
			return;
		}
		const files = await pickInputFiles([
			'jpg',
			'jpeg',
			'png',
			'tiff',
			'tif',
			'webp',
			'heic',
			'dng',
			'arw',
			'cr2',
			'cr3',
			'nef',
			'raf'
		]);
		if (files.length === 0) return;

		busy = true;
		try {
			inspected = await inspectMetadata(files[0]);
		} catch (err) {
			errorMsg = formatUnknownError(err);
		} finally {
			busy = false;
		}
	}

	async function handleStripPrivacy(): Promise<void> {
		if (!inspected) return;
		errorMsg = null;
		busy = true;
		try {
			const ext = inspected.path.split('.').pop() ?? 'jpg';
			const outputPath = deriveOutputPath(inspected.path, ext, '_clean');
			const whitelistTags: string[] = [];
			if (keepCopyright) whitelistTags.push('-Copyright');
			if (keepCreateDate) whitelistTags.push('-CreateDate');

			stripResult = await stripMetadataPrivacy({
				inputPath: inspected.path,
				outputPath,
				stripGpsOnly,
				whitelistTags
			});
		} catch (err) {
			errorMsg = formatUnknownError(err);
		} finally {
			busy = false;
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
	aria-label="RAW Calibration & Metadata Privacy"
	class="space-y-3 rounded-lg border border-zinc-800/90 bg-zinc-900/40 p-3.5"
>
	<!-- RAW Development Controls -->
	<div class="flex flex-wrap items-center justify-between gap-3">
		<div class="flex flex-wrap items-center gap-3 text-xs text-zinc-300">
			<label class="inline-flex items-center gap-1.5 text-zinc-400">
				<span>White Balance</span>
				<select
					aria-label="White balance RAW"
					value={options.whiteBalance}
					onchange={(e) =>
						onChangeOptions({
							...options,
							whiteBalance: e.currentTarget.value as WhiteBalanceMode
						})}
					class="rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 text-xs text-zinc-100 focus:border-emerald-500 focus:outline-none"
				>
					<option value="asShot">As Shot</option>
					<option value="auto">Auto</option>
					<option value="daylight">Daylight</option>
				</select>
			</label>

			<label class="inline-flex items-center gap-1.5 text-zinc-400">
				<span>ICC Profile</span>
				<select
					aria-label="Profil warna ICC"
					value={options.iccProfile}
					onchange={(e) =>
						onChangeOptions({
							...options,
							iccProfile: e.currentTarget.value as IccColorSpace
						})}
					class="rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 text-xs text-zinc-100 focus:border-emerald-500 focus:outline-none"
				>
					<option value="srgb">sRGB</option>
					<option value="displayP3">Display P3</option>
					<option value="adobeRgb">AdobeRGB</option>
				</select>
			</label>

			<label class="inline-flex cursor-pointer items-center gap-1.5">
				<input
					type="checkbox"
					checked={options.bitDepth16}
					onchange={(e) =>
						onChangeOptions({ ...options, bitDepth16: e.currentTarget.checked })}
					class="accent-emerald-500"
				/>
				<span>TIFF 16-bit</span>
			</label>
		</div>

		<!-- Exiv2 Metadata Inspector Trigger -->
		<button
			type="button"
			disabled={busy}
			onclick={() => void handleInspectFile()}
			class="inline-flex items-center gap-1.5 rounded-md border border-zinc-700 bg-zinc-800 px-2.5 py-1 text-[11px] font-medium text-zinc-200 transition-colors hover:bg-zinc-700 disabled:opacity-50"
		>
			<Search class="h-3.5 w-3.5 text-emerald-400" />
			Inspeksi & Strip Metadata (Exiv2)
		</button>
	</div>

	{#if errorMsg}
		<div
			class="flex items-center gap-2 rounded border border-red-500/30 bg-red-950/30 px-2.5 py-1.5 text-[11px] text-red-300"
		>
			<AlertCircle class="h-3.5 w-3.5 shrink-0" />
			<span>{errorMsg}</span>
		</div>
	{/if}

	{#if inspected}
		<div class="space-y-2.5 rounded-md border border-zinc-800 bg-zinc-950/80 p-3 text-xs">
			<div class="flex flex-wrap items-center justify-between gap-2">
				<div class="flex items-center gap-2">
					{#if inspected.hasGps}
						<ShieldAlert class="h-4 w-4 text-amber-400" />
						<span class="font-medium text-amber-300">GPS Terdeteksi</span>
					{:else}
						<ShieldCheck class="h-4 w-4 text-emerald-400" />
						<span class="font-medium text-emerald-300">Tanpa Koordinat GPS</span>
					{/if}
					<span class="font-mono text-[11px] text-zinc-500">
						EXIF {inspected.exifCount} · IPTC {inspected.iptcCount} · XMP {inspected.xmpCount}
					</span>
				</div>

				<button
					type="button"
					disabled={busy}
					onclick={() => void handleStripPrivacy()}
					class="inline-flex items-center gap-1.5 rounded border border-emerald-500/40 bg-emerald-600 px-2.5 py-1 text-[11px] font-medium text-zinc-950 hover:bg-emerald-500 disabled:opacity-50"
				>
					<Eraser class="h-3.5 w-3.5" />
					{busy ? 'Memproses...' : 'Hapus Metadata Lossless'}
				</button>
			</div>

			<div class="flex flex-wrap items-center gap-4 text-[11px] text-zinc-300">
				<label class="inline-flex cursor-pointer items-center gap-1.5">
					<input type="checkbox" bind:checked={stripGpsOnly} class="accent-emerald-500" />
					<span>Hapus GPS saja</span>
				</label>
				<label class="inline-flex cursor-pointer items-center gap-1.5">
					<input
						type="checkbox"
						disabled={stripGpsOnly}
						bind:checked={keepCopyright}
						class="accent-emerald-500"
					/>
					<span>Pertahankan -Copyright</span>
				</label>
				<label class="inline-flex cursor-pointer items-center gap-1.5">
					<input
						type="checkbox"
						disabled={stripGpsOnly}
						bind:checked={keepCreateDate}
						class="accent-emerald-500"
					/>
					<span>Pertahankan -CreateDate</span>
				</label>
			</div>

			{#if stripResult}
				<div
					class="rounded border border-emerald-500/30 bg-emerald-950/30 px-2.5 py-1.5 font-mono text-[11px] text-emerald-300"
				>
					Selesai ({stripResult.losslessApp1Surgery ? 'Lossless APP1 Surgery' : 'Exiv2 Container'}):
					{stripResult.removedTags} tag dihapus · {formatBytes(stripResult.inputBytes)} →
					{formatBytes(stripResult.outputBytes)}
				</div>
			{/if}
		</div>
	{/if}
</section>
