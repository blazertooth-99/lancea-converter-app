<script lang="ts">
	import {
		Cpu,
		Download,
		Trash2,
		ShieldCheck,
		Sparkles,
		Maximize2,
		Layers,
		Columns2,
		Image as ImageIcon,
		AlertCircle,
		CheckCircle2,
		RefreshCw
	} from 'lucide-svelte';
	import {
		applySmartCanvas,
		deleteAiModel,
		deriveOutputPath,
		downloadAiModel,
		pickInputFiles
	} from '$lib/ipc/converter';
	import {
		formatBytes,
		formatJobError,
		type AiJobOptions,
		type AiModelStatus,
		type AiRuntimeReport,
		type BatchQueueItem,
		type BgRemovePreset,
		type CanvasBackground,
		type JobError,
		type SmartCanvasResult,
		type UpscaleFactor
	} from '$lib/types/job';

	interface Props {
		options: AiJobOptions;
		models: AiModelStatus[];
		runtime: AiRuntimeReport | null;
		completedAiItems: BatchQueueItem[];
		targetFormat: string;
		isDesktop: boolean;
		onChangeOptions: (next: AiJobOptions) => void;
		onRefreshModels: () => Promise<void>;
		onCompareItem: (item: BatchQueueItem) => void;
	}

	let {
		options,
		models,
		runtime,
		completedAiItems,
		targetFormat,
		isDesktop,
		onChangeOptions,
		onRefreshModels,
		onCompareItem
	}: Props = $props();

	let downloadingId = $state<string | null>(null);
	let downloadPercent = $state<number>(0);
	let downloadStage = $state<string>('');
	let panelError = $state<string | null>(null);
	let canvasBusy = $state(false);
	let canvasResult = $state<SmartCanvasResult | null>(null);
	let selectedCutoutJobId = $state<string>('');

	let latestCompletedAi = $derived(
		completedAiItems.find((i) => i.jobId === selectedCutoutJobId) ?? completedAiItems[0] ?? null
	);

	let bgKind = $derived(options.bgRemove.canvas.background.kind);

	async function handleDownload(modelId: string): Promise<void> {
		panelError = null;
		if (!isDesktop) {
			panelError = 'Jalankan via `npm run tauri dev` untuk mengunduh & memverifikasi model ONNX lokal.';
			return;
		}
		downloadingId = modelId;
		downloadPercent = 0;
		downloadStage = 'Menghubungkan...';
		try {
			await downloadAiModel(modelId, (ev) => {
				if (ev.event === 'started') {
					downloadPercent = 1;
					downloadStage = 'Memulai unduhan...';
				} else if (ev.event === 'progress') {
					downloadPercent = ev.data.percent;
					downloadStage = ev.data.stage;
				} else if (ev.event === 'verifying') {
					downloadPercent = 99;
					downloadStage = 'Memverifikasi SHA-256...';
				} else if (ev.event === 'completed') {
					downloadPercent = 100;
					downloadStage = 'Terverifikasi (100% Offline)';
				} else if (ev.event === 'failed') {
					panelError = formatJobError(ev.data.error);
				}
			});
			await onRefreshModels();
		} catch (err) {
			panelError = formatUnknownError(err);
		} finally {
			downloadingId = null;
		}
	}

	async function handleDeleteModel(modelId: string): Promise<void> {
		panelError = null;
		try {
			await deleteAiModel(modelId);
			await onRefreshModels();
		} catch (err) {
			panelError = formatUnknownError(err);
		}
	}

	function setPreset(preset: BgRemovePreset): void {
		const defaultModel = preset === 'fastCpu' ? 'isnet-general' : 'birefnet-v1';
		onChangeOptions({
			...options,
			bgRemove: {
				...options.bgRemove,
				preset,
				modelId: defaultModel
			}
		});
	}

	function setBackgroundKind(kind: CanvasBackground['kind']): void {
		let nextBg: CanvasBackground;
		switch (kind) {
			case 'transparent':
				nextBg = { kind: 'transparent' };
				break;
			case 'solid':
				nextBg = { kind: 'solid', hex: '#ffffff' };
				break;
			case 'passportRed':
				nextBg = { kind: 'passportRed' };
				break;
			case 'passportBlue':
				nextBg = { kind: 'passportBlue' };
				break;
			case 'gradient':
				nextBg = { kind: 'gradient', startHex: '#0f172a', endHex: '#334155', angleDeg: 135 };
				break;
			case 'customImage':
				nextBg = { kind: 'customImage', path: '' };
				break;
		}
		onChangeOptions({
			...options,
			bgRemove: {
				...options.bgRemove,
				canvas: {
					...options.bgRemove.canvas,
					background: nextBg
				}
			}
		});
	}

	async function handlePickCustomBg(): Promise<void> {
		if (!isDesktop) return;
		const files = await pickInputFiles(['png', 'jpg', 'jpeg', 'webp']);
		if (files.length === 0) return;
		onChangeOptions({
			...options,
			bgRemove: {
				...options.bgRemove,
				canvas: {
					...options.bgRemove.canvas,
					background: { kind: 'customImage', path: files[0] }
				}
			}
		});
	}

	async function handleApplySmartCanvas(): Promise<void> {
		if (!latestCompletedAi) return;
		panelError = null;
		canvasBusy = true;
		try {
			const fmt = targetFormat === 'jpg' ? 'jpg' : targetFormat === 'webp' ? 'webp' : 'png';
			const outputPath = deriveOutputPath(latestCompletedAi.outputPath, fmt, '_canvas');
			canvasResult = await applySmartCanvas({
				inputPath: latestCompletedAi.outputPath,
				outputPath,
				targetFormat: fmt,
				canvas: options.bgRemove.canvas
			});
		} catch (err) {
			panelError = formatUnknownError(err);
		} finally {
			canvasBusy = false;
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
	aria-label="AI Studio Offline Controls"
	class="space-y-3.5 rounded-lg border border-zinc-800/90 bg-zinc-900/40 p-3.5"
>
	<!-- Runtime & Task Switcher Header -->
	<div class="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800/80 pb-2.5">
		<div class="flex items-center gap-1.5">
			<button
				type="button"
				onclick={() => onChangeOptions({ ...options, task: 'bgRemove' })}
				class="inline-flex items-center gap-1.5 rounded border px-2.5 py-1 text-xs font-medium transition-colors {options.task ===
				'bgRemove'
					? 'border-emerald-500/40 bg-emerald-950/40 text-emerald-300'
					: 'border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200'}"
			>
				<Sparkles class="h-3.5 w-3.5" />
				Hapus Background (ONNX)
			</button>
			<button
				type="button"
				onclick={() => onChangeOptions({ ...options, task: 'upscale' })}
				class="inline-flex items-center gap-1.5 rounded border px-2.5 py-1 text-xs font-medium transition-colors {options.task ===
				'upscale'
					? 'border-emerald-500/40 bg-emerald-950/40 text-emerald-300'
					: 'border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200'}"
			>
				<Maximize2 class="h-3.5 w-3.5" />
				AI Upscaler 2x / 4x
			</button>
		</div>

		<div class="flex flex-wrap items-center gap-2 text-[11px]">
			{#if runtime}
				<span
					class="inline-flex items-center gap-1 rounded border border-zinc-800 bg-zinc-950 px-2 py-0.5 font-mono text-zinc-400"
				>
					<Cpu class="h-3 w-3 text-emerald-400" />
					ORT ({runtime.ort.ortStrategy}):
					{runtime.ort.epPriorityChain.map((e) => e.label).join(' → ')}
				</span>
			{/if}
			<button
				type="button"
				disabled={!isDesktop}
				onclick={() => void onRefreshModels()}
				class="inline-flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2 py-1 text-[11px] text-zinc-200 hover:bg-zinc-700 disabled:opacity-50"
			>
				<RefreshCw class="h-3 w-3" />
				Refresh
			</button>
		</div>
	</div>

	{#if panelError}
		<div
			class="flex items-center gap-2 rounded border border-red-500/30 bg-red-950/30 px-2.5 py-1.5 text-[11px] text-red-300"
		>
			<AlertCircle class="h-3.5 w-3.5 shrink-0" />
			<span>{panelError}</span>
		</div>
	{/if}

	{#if options.task === 'bgRemove'}
		<!-- Preset & Model Selection -->
		<div class="flex flex-wrap items-center gap-4 text-xs text-zinc-300">
			<label class="inline-flex items-center gap-1.5 text-zinc-400">
				<span>Preset</span>
				<select
					aria-label="Preset penghapus background"
					value={options.bgRemove.preset}
					onchange={(e) => setPreset(e.currentTarget.value as BgRemovePreset)}
					class="rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 text-xs text-zinc-100 focus:border-emerald-500 focus:outline-none"
				>
					<option value="fastCpu">Mode Cepat (CPU-friendly)</option>
					<option value="studioGpu">Mode Studio (GPU Akurasi Tinggi)</option>
				</select>
			</label>

			<label class="inline-flex items-center gap-1.5 text-zinc-400">
				<span>Model ONNX</span>
				<select
					aria-label="Model ONNX aktif"
					value={options.bgRemove.modelId}
					onchange={(e) =>
						onChangeOptions({
							...options,
							bgRemove: { ...options.bgRemove, modelId: e.currentTarget.value }
						})}
					class="rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 font-mono text-xs text-zinc-100 focus:border-emerald-500 focus:outline-none"
				>
					<option value="isnet-general">IS-Net General (Apache-2.0)</option>
					<option value="birefnet-general-lite">BiRefNet-general-lite (MIT)</option>
					<option value="birefnet-v1">BiRefNet v1 Studio (MIT)</option>
					<option value="ben2-base">BEN2_Base Studio (MIT)</option>
				</select>
			</label>
		</div>

		<!-- Offline Model Manager (MIT / Apache-2.0 Only + SHA-256) -->
		<div class="space-y-2 rounded-md border border-zinc-800 bg-zinc-950/70 p-2.5">
			<div class="flex items-center justify-between text-[11px]">
				<span class="font-medium text-zinc-300">
					Offline Model Manager (MIT / Apache-2.0 · Verifikasi SHA-256 Wajib)
				</span>
				<span class="font-mono text-[10px] text-zinc-500">100% Offline setelah terunduh</span>
			</div>

			{#if models.length > 0}
				<div class="grid grid-cols-1 gap-2 md:grid-cols-2">
					{#each models as item (item.manifest.id)}
						{@const isDownloading = downloadingId === item.manifest.id}
						<div
							class="flex flex-col justify-between gap-2 rounded border border-zinc-800/90 bg-zinc-900/60 p-2 text-xs"
						>
							<div class="flex items-start justify-between gap-2">
								<div class="min-w-0">
									<div class="flex flex-wrap items-center gap-1.5">
										<span class="font-medium text-zinc-100">{item.manifest.name}</span>
										<span
											class="rounded border border-zinc-700 bg-zinc-950 px-1 py-0.5 font-mono text-[10px] text-zinc-400"
										>
											{item.manifest.license}
										</span>
										<span class="font-mono text-[10px] text-zinc-500 tabular-nums">
											{formatBytes(item.installed ? item.localBytes : item.manifest.sizeBytes)}
										</span>
									</div>
									<p class="mt-0.5 text-[11px] text-zinc-500">{item.manifest.description}</p>
								</div>

								<div class="shrink-0">
									{#if item.installed && item.verified}
										<div class="flex items-center gap-1">
											<span
												class="inline-flex items-center gap-1 rounded border border-emerald-500/35 bg-emerald-950/40 px-1.5 py-0.5 text-[10px] text-emerald-300"
											>
												<ShieldCheck class="h-3 w-3" />
												Offline
											</span>
											<button
												type="button"
												onclick={() => void handleDeleteModel(item.manifest.id)}
												aria-label="Hapus model {item.manifest.name}"
												class="rounded border border-zinc-800 p-1 text-zinc-500 hover:border-red-500/40 hover:text-red-400"
											>
												<Trash2 class="h-3 w-3" />
											</button>
										</div>
									{:else}
										<button
											type="button"
											disabled={downloadingId !== null}
											onclick={() => void handleDownload(item.manifest.id)}
											class="inline-flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2 py-1 text-[11px] font-medium text-zinc-200 hover:bg-zinc-700 disabled:opacity-50"
										>
											<Download class="h-3 w-3 text-emerald-400" />
											{isDownloading ? `${Math.round(downloadPercent)}%` : 'Unduh'}
										</button>
									{/if}
								</div>
							</div>

							{#if isDownloading}
								<div class="space-y-1">
									<div class="text-[10px] text-zinc-400">{downloadStage}</div>
									<div class="h-1 w-full overflow-hidden rounded-full bg-zinc-800">
										<div
											class="h-full w-full origin-left bg-emerald-500 transition-transform duration-150"
											style="transform: scaleX({Math.max(0, Math.min(1, downloadPercent / 100))});"
										></div>
									</div>
								</div>
							{/if}
						</div>
					{/each}
				</div>
			{:else}
				<p class="text-[11px] text-zinc-500">
					{isDesktop
						? 'Memuat manifes model lokal...'
						: 'Preview mode: daftar model lokal aktif saat dijalankan via `npm run tauri dev`.'}
				</p>
			{/if}
		</div>

		<!-- Smart Canvas Pasca-Potong -->
		<div class="space-y-2.5 rounded-md border border-zinc-800 bg-zinc-950/70 p-2.5 text-xs">
			<div class="flex flex-wrap items-center justify-between gap-2">
				<span class="inline-flex items-center gap-1.5 font-medium text-zinc-200">
					<Layers class="h-3.5 w-3.5 text-emerald-400" />
					Smart Canvas Pasca-Potong
				</span>

				{#if latestCompletedAi}
					<div class="flex items-center gap-2">
						<button
							type="button"
							onclick={() => onCompareItem(latestCompletedAi!)}
							class="inline-flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2 py-1 text-[11px] text-zinc-200 hover:border-emerald-500/50 hover:text-emerald-300"
						>
							<Columns2 class="h-3 w-3" />
							Before / After
						</button>
						<button
							type="button"
							disabled={canvasBusy}
							onclick={() => void handleApplySmartCanvas()}
							class="inline-flex items-center gap-1 rounded border border-emerald-500/40 bg-emerald-600 px-2.5 py-1 text-[11px] font-medium text-zinc-950 hover:bg-emerald-500 disabled:opacity-50"
						>
							{canvasBusy ? 'Menerapkan...' : 'Ekspor Smart Canvas'}
						</button>
					</div>
				{/if}
			</div>

			<div class="flex flex-wrap items-center gap-3 text-zinc-300">
				<label class="inline-flex items-center gap-1.5 text-zinc-400">
					<span>Latar</span>
					<select
						aria-label="Latar belakang Smart Canvas"
						value={bgKind}
						onchange={(e) => setBackgroundKind(e.currentTarget.value as CanvasBackground['kind'])}
						class="rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 text-xs text-zinc-100 focus:border-emerald-500 focus:outline-none"
					>
						<option value="transparent">Transparan (RGBA)</option>
						<option value="solid">Warna Solid</option>
						<option value="passportRed">Pasfoto Merah (#DB1514)</option>
						<option value="passportBlue">Pasfoto Biru (#0B4EA2)</option>
						<option value="gradient">Gradien</option>
						<option value="customImage">Gambar Kustom</option>
					</select>
				</label>

				{#if options.bgRemove.canvas.background.kind === 'solid'}
					<label class="inline-flex items-center gap-1.5">
						<input
							type="color"
							value={options.bgRemove.canvas.background.hex}
							onchange={(e) =>
								onChangeOptions({
									...options,
									bgRemove: {
										...options.bgRemove,
										canvas: {
											...options.bgRemove.canvas,
											background: { kind: 'solid', hex: e.currentTarget.value }
										}
									}
								})}
							class="h-6 w-7 cursor-pointer rounded border border-zinc-700 bg-zinc-950"
						/>
						<span class="font-mono text-[11px] text-zinc-400">
							{options.bgRemove.canvas.background.hex}
						</span>
					</label>
				{:else if options.bgRemove.canvas.background.kind === 'gradient'}
					{@const grad = options.bgRemove.canvas.background}
					<div class="inline-flex items-center gap-1.5">
						<input
							type="color"
							aria-label="Warna awal gradien"
							value={grad.startHex}
							onchange={(e) =>
								onChangeOptions({
									...options,
									bgRemove: {
										...options.bgRemove,
										canvas: {
											...options.bgRemove.canvas,
											background: { ...grad, startHex: e.currentTarget.value }
										}
									}
								})}
							class="h-6 w-7 cursor-pointer rounded border border-zinc-700 bg-zinc-950"
						/>
						<input
							type="color"
							aria-label="Warna akhir gradien"
							value={grad.endHex}
							onchange={(e) =>
								onChangeOptions({
									...options,
									bgRemove: {
										...options.bgRemove,
										canvas: {
											...options.bgRemove.canvas,
											background: { ...grad, endHex: e.currentTarget.value }
										}
									}
								})}
							class="h-6 w-7 cursor-pointer rounded border border-zinc-700 bg-zinc-950"
						/>
					</div>
				{:else if options.bgRemove.canvas.background.kind === 'customImage'}
					<button
						type="button"
						onclick={() => void handlePickCustomBg()}
						class="inline-flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2 py-0.5 text-[11px] text-zinc-200 hover:bg-zinc-700"
					>
						<ImageIcon class="h-3 w-3 text-emerald-400" />
						{options.bgRemove.canvas.background.path ? 'Ganti Gambar Latar' : 'Pilih Gambar Latar'}
					</button>
				{/if}

				<label class="inline-flex cursor-pointer items-center gap-1.5">
					<input
						type="checkbox"
						checked={options.bgRemove.canvas.autoTrim}
						onchange={(e) =>
							onChangeOptions({
								...options,
								bgRemove: {
									...options.bgRemove,
									canvas: { ...options.bgRemove.canvas, autoTrim: e.currentTarget.checked }
								}
							})}
						class="accent-emerald-500"
					/>
					<span>Auto-Trim Margin</span>
				</label>

				<label class="inline-flex items-center gap-1.5 text-zinc-400">
					<span>Padding</span>
					<input
						type="number"
						min="0"
						max="512"
						step="4"
						value={options.bgRemove.canvas.paddingPx}
						onchange={(e) =>
							onChangeOptions({
								...options,
								bgRemove: {
									...options.bgRemove,
									canvas: {
										...options.bgRemove.canvas,
										paddingPx: Math.max(0, Number(e.currentTarget.value) || 0)
									}
								}
							})}
						class="w-16 rounded border border-zinc-700 bg-zinc-950 px-1.5 py-0.5 font-mono text-xs text-zinc-100 tabular-nums focus:border-emerald-500 focus:outline-none"
					/>
					<span>px</span>
				</label>

				<label class="inline-flex items-center gap-1.5 text-zinc-400">
					<span>Radius</span>
					<input
						type="number"
						min="0"
						max="256"
						step="4"
						value={options.bgRemove.canvas.cornerRadiusPx}
						onchange={(e) =>
							onChangeOptions({
								...options,
								bgRemove: {
									...options.bgRemove,
									canvas: {
										...options.bgRemove.canvas,
										cornerRadiusPx: Math.max(0, Number(e.currentTarget.value) || 0)
									}
								}
							})}
						class="w-16 rounded border border-zinc-700 bg-zinc-950 px-1.5 py-0.5 font-mono text-xs text-zinc-100 tabular-nums focus:border-emerald-500 focus:outline-none"
					/>
					<span>px</span>
				</label>
			</div>

			{#if canvasResult}
				<div
					class="flex items-center gap-1.5 rounded border border-emerald-500/30 bg-emerald-950/30 px-2 py-1 font-mono text-[11px] text-emerald-300"
				>
					<CheckCircle2 class="h-3.5 w-3.5 shrink-0" />
					Smart Canvas tersimpan: {canvasResult.width}×{canvasResult.height} ·
					{formatBytes(canvasResult.outputBytes)}
				</div>
			{/if}
		</div>
	{:else}
		<!-- AI Image Upscaler & Restoration (realesrgan-ncnn-vulkan + VRAM-safe tiling) -->
		<div class="space-y-2.5 text-xs text-zinc-300">
			<div class="flex flex-wrap items-center gap-4">
				<label class="inline-flex items-center gap-1.5 text-zinc-400">
					<span>Skala</span>
					<select
						aria-label="Faktor upscale AI"
						value={options.upscale.scale}
						onchange={(e) =>
							onChangeOptions({
								...options,
								upscale: { ...options.upscale, scale: e.currentTarget.value as UpscaleFactor }
							})}
						class="rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 font-mono text-xs text-zinc-100 focus:border-emerald-500 focus:outline-none"
					>
						<option value="2">2x Restorasi</option>
						<option value="4">4x Ultra Detail</option>
					</select>
				</label>

				<label class="inline-flex items-center gap-1.5 text-zinc-400">
					<span>Model</span>
					<select
						aria-label="Model Real-ESRGAN"
						value={options.upscale.modelName}
						onchange={(e) =>
							onChangeOptions({
								...options,
								upscale: { ...options.upscale, modelName: e.currentTarget.value }
							})}
						class="rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 font-mono text-xs text-zinc-100 focus:border-emerald-500 focus:outline-none"
					>
						<option value="realesrgan-x4plus">realesrgan-x4plus (Foto)</option>
						<option value="realesrgan-x4plus-anime">realesrgan-x4plus-anime (Ilustrasi)</option>
					</select>
				</label>

				<label class="inline-flex items-center gap-1.5 text-zinc-400">
					<span>VRAM-Safe Tile</span>
					<select
						aria-label="Ukuran tile VRAM-safe"
						value={options.upscale.tileSize}
						onchange={(e) =>
							onChangeOptions({
								...options,
								upscale: { ...options.upscale, tileSize: Number(e.currentTarget.value) }
							})}
						class="rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 font-mono text-xs text-zinc-100 tabular-nums focus:border-emerald-500 focus:outline-none"
					>
						<option value={128}>128 px (VRAM rendah)</option>
						<option value={256}>256 px (Aman · Default)</option>
						<option value={400}>400 px (VRAM 8GB+)</option>
						<option value={512}>512 px (VRAM 12GB+)</option>
					</select>
				</label>

				{#if runtime}
					<span
						class="rounded border px-2 py-0.5 font-mono text-[10px] {runtime.upscaler.available
							? 'border-emerald-500/35 bg-emerald-950/30 text-emerald-300'
							: 'border-amber-500/35 bg-amber-950/30 text-amber-300'}"
					>
						realesrgan-ncnn-vulkan: {runtime.upscaler.available ? 'Siap' : 'Opsional (Belum ada)'}
					</span>
				{/if}
			</div>

			<label class="flex items-center gap-2 text-zinc-400">
				<span class="shrink-0 text-[11px]">Path `realesrgan-ncnn-vulkan` (Opsional):</span>
				<input
					type="text"
					placeholder="Otomatis (sidecar / PATH)"
					value={options.upscale.customBinaryPath}
					onchange={(e) =>
						onChangeOptions({
							...options,
							upscale: { ...options.upscale, customBinaryPath: e.currentTarget.value.trim() }
						})}
					class="w-72 max-w-full rounded border border-zinc-800 bg-zinc-950 px-2 py-1 font-mono text-[11px] text-zinc-200 placeholder:text-zinc-600 focus:border-emerald-500 focus:outline-none"
				/>
			</label>
		</div>
	{/if}
</section>
