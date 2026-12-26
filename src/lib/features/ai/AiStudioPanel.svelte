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
				nextBg = { kind: 'gradient', startHex: '#2b2520', endHex: '#5c4e43', angleDeg: 135 };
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

<div aria-label="Kontrol AI Studio Offline" class="space-y-4 text-xs">
	<!-- Segmented Task Switcher & Runtime -->
	<div class="flex flex-wrap items-center justify-between gap-2 border-b border-line pb-3">
		<div class="inline-flex items-center gap-1 rounded-lg bg-canvas p-0.5 border border-line">
			<button
				type="button"
				onclick={() => onChangeOptions({ ...options, task: 'bgRemove' })}
				class="inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors {options.task ===
				'bgRemove'
					? 'bg-surface text-accent shadow-2xs'
					: 'text-ink-muted hover:text-ink'}"
			>
				<Sparkles class="h-3.5 w-3.5" />
				Hapus Background
			</button>
			<button
				type="button"
				onclick={() => onChangeOptions({ ...options, task: 'upscale' })}
				class="inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors {options.task ===
				'upscale'
					? 'bg-surface text-accent shadow-2xs'
					: 'text-ink-muted hover:text-ink'}"
			>
				<Maximize2 class="h-3.5 w-3.5" />
				AI Upscaler 2x / 4x
			</button>
		</div>

		<div class="flex flex-wrap items-center gap-2 text-[11px]">
			{#if runtime}
				<span
					class="inline-flex items-center gap-1 rounded-md bg-surface-subtle px-2 py-0.5 font-mono text-ink-secondary"
				>
					<Cpu class="h-3 w-3 text-accent" />
					{runtime.ort.epPriorityChain.map((e) => e.label).join(' → ')}
				</span>
			{/if}
			<button
				type="button"
				disabled={!isDesktop}
				onclick={() => void onRefreshModels()}
				class="inline-flex items-center gap-1 rounded-lg border border-line-strong bg-canvas px-2.5 py-1 text-[11px] font-medium text-ink transition-colors hover:bg-surface-subtle disabled:opacity-50"
			>
				<RefreshCw class="h-3 w-3" />
				Refresh
			</button>
		</div>
	</div>

	{#if panelError}
		<div class="flex items-center gap-2 rounded-lg bg-danger-soft px-3 py-2 text-[11px] text-danger">
			<AlertCircle class="h-3.5 w-3.5 shrink-0" />
			<span>{panelError}</span>
		</div>
	{/if}

	{#if options.task === 'bgRemove'}
		<!-- Preset & Model Selection -->
		<div class="flex flex-wrap items-center gap-4 text-ink-secondary">
			<label class="inline-flex items-center gap-2">
				<span class="text-ink-muted">Preset</span>
				<select
					aria-label="Preset penghapus background"
					value={options.bgRemove.preset}
					onchange={(e) => setPreset(e.currentTarget.value as BgRemovePreset)}
					class="rounded-md border border-line-strong bg-canvas px-2.5 py-1 text-xs text-ink focus:border-accent focus:outline-none"
				>
					<option value="fastCpu">Mode Cepat (CPU-friendly)</option>
					<option value="studioGpu">Mode Studio (Akurasi Tinggi)</option>
				</select>
			</label>

			<label class="inline-flex items-center gap-2">
				<span class="text-ink-muted">Model ONNX</span>
				<select
					aria-label="Model ONNX aktif"
					value={options.bgRemove.modelId}
					onchange={(e) =>
						onChangeOptions({
							...options,
							bgRemove: { ...options.bgRemove, modelId: e.currentTarget.value }
						})}
					class="rounded-md border border-line-strong bg-canvas px-2.5 py-1 font-mono text-xs text-ink focus:border-accent focus:outline-none"
				>
					<option value="isnet-general">IS-Net General (Apache-2.0)</option>
					<option value="birefnet-general-lite">BiRefNet-general-lite (MIT)</option>
					<option value="birefnet-v1">BiRefNet v1 Studio (MIT)</option>
					<option value="ben2-base">BEN2_Base Studio (MIT)</option>
				</select>
			</label>
		</div>

		<!-- Flattened Offline Model Manager -->
		<div class="space-y-2 border-t border-line pt-3">
			<div class="flex items-center justify-between text-[11px]">
				<span class="font-medium text-ink">Model Lokal (SHA-256)</span>
				<span class="text-[10px] text-ink-muted">100% offline setelah terunduh</span>
			</div>

			{#if models.length > 0}
				<div class="grid grid-cols-1 gap-2 md:grid-cols-2">
					{#each models as item (item.manifest.id)}
						{@const isDownloading = downloadingId === item.manifest.id}
						<div class="flex flex-col justify-between gap-2 rounded-lg bg-canvas/85 p-2.5">
							<div class="flex items-start justify-between gap-2">
								<div class="min-w-0">
									<div class="flex flex-wrap items-center gap-1.5">
										<span class="font-medium text-ink">{item.manifest.name}</span>
										<span class="rounded bg-surface-subtle px-1.5 py-0.5 font-mono text-[10px] text-ink-secondary">
											{item.manifest.license}
										</span>
										<span class="font-mono text-[10px] text-ink-muted tabular-nums">
											{formatBytes(item.installed ? item.localBytes : item.manifest.sizeBytes)}
										</span>
									</div>
									<p class="mt-0.5 text-[11px] text-ink-muted">{item.manifest.description}</p>
								</div>

								<div class="shrink-0">
									{#if item.installed && item.verified}
										<div class="flex items-center gap-1">
											<span
												class="inline-flex items-center gap-1 rounded-full bg-success-soft px-2 py-0.5 text-[10px] font-medium text-success"
											>
												<ShieldCheck class="h-3 w-3" />
												Offline
											</span>
											<button
												type="button"
												onclick={() => void handleDeleteModel(item.manifest.id)}
												aria-label="Hapus model {item.manifest.name}"
												class="rounded-md border border-line bg-surface p-1 text-ink-muted hover:border-danger/40 hover:text-danger"
											>
												<Trash2 class="h-3 w-3" />
											</button>
										</div>
									{:else}
										<button
											type="button"
											disabled={downloadingId !== null}
											onclick={() => void handleDownload(item.manifest.id)}
											class="inline-flex items-center gap-1 rounded-lg border border-line-strong bg-surface px-2.5 py-1 text-[11px] font-medium text-ink transition-colors hover:bg-surface-subtle disabled:opacity-50"
										>
											<Download class="h-3 w-3 text-accent" />
											{isDownloading ? `${Math.round(downloadPercent)}%` : 'Unduh'}
										</button>
									{/if}
								</div>
							</div>

							{#if isDownloading}
								<div class="space-y-1">
									<div class="text-[10px] text-ink-muted">{downloadStage}</div>
									<div class="h-1 w-full overflow-hidden rounded-full bg-surface-subtle">
										<div
											class="h-full w-full origin-left bg-accent transition-transform duration-150"
											style="transform: scaleX({Math.max(0, Math.min(1, downloadPercent / 100))});"
										></div>
									</div>
								</div>
							{/if}
						</div>
					{/each}
				</div>
			{:else}
				<p class="text-[11px] text-ink-muted">
					{isDesktop
						? 'Memuat daftar model lokal...'
						: 'Daftar model lokal aktif saat dijalankan pada aplikasi desktop Tauri.'}
				</p>
			{/if}
		</div>

		<!-- Smart Canvas Section -->
		<div class="space-y-2.5 border-t border-line pt-3">
			<div class="flex flex-wrap items-center justify-between gap-2">
				<span class="inline-flex items-center gap-1.5 font-medium text-ink">
					<Layers class="h-3.5 w-3.5 text-accent" />
					Smart Canvas Pasca-Potong
				</span>

				{#if latestCompletedAi}
					<div class="flex items-center gap-2">
						<button
							type="button"
							onclick={() => onCompareItem(latestCompletedAi!)}
							class="inline-flex items-center gap-1 rounded-lg border border-line-strong bg-canvas px-2.5 py-1 text-[11px] font-medium text-ink hover:bg-surface-subtle"
						>
							<Columns2 class="h-3 w-3 text-accent" />
							Bandingkan
						</button>
						<button
							type="button"
							disabled={canvasBusy}
							onclick={() => void handleApplySmartCanvas()}
							class="inline-flex items-center gap-1 rounded-lg bg-accent px-3 py-1 text-[11px] font-medium text-accent-ink hover:bg-accent-hover disabled:opacity-50"
						>
							{canvasBusy ? 'Menerapkan...' : 'Ekspor Smart Canvas'}
						</button>
					</div>
				{/if}
			</div>

			<div class="flex flex-wrap items-center gap-3 text-ink-secondary">
				<label class="inline-flex items-center gap-2">
					<span class="text-ink-muted">Latar</span>
					<select
						aria-label="Latar belakang Smart Canvas"
						value={bgKind}
						onchange={(e) => setBackgroundKind(e.currentTarget.value as CanvasBackground['kind'])}
						class="rounded-md border border-line-strong bg-canvas px-2 py-1 text-xs text-ink focus:border-accent focus:outline-none"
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
							class="h-6 w-7 cursor-pointer rounded border border-line-strong bg-canvas"
						/>
						<span class="font-mono text-[11px] text-ink-muted">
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
							class="h-6 w-7 cursor-pointer rounded border border-line-strong bg-canvas"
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
							class="h-6 w-7 cursor-pointer rounded border border-line-strong bg-canvas"
						/>
					</div>
				{:else if options.bgRemove.canvas.background.kind === 'customImage'}
					<button
						type="button"
						onclick={() => void handlePickCustomBg()}
						class="inline-flex items-center gap-1 rounded-lg border border-line-strong bg-canvas px-2.5 py-1 text-[11px] font-medium text-ink hover:bg-surface-subtle"
					>
						<ImageIcon class="h-3 w-3 text-accent" />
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
					/>
					<span>Auto-Trim</span>
				</label>

				<label class="inline-flex items-center gap-1.5 text-ink-muted">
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
						class="w-16 rounded-md border border-line-strong bg-canvas px-1.5 py-0.5 font-mono text-xs text-ink tabular-nums focus:border-accent focus:outline-none"
					/>
					<span>px</span>
				</label>

				<label class="inline-flex items-center gap-1.5 text-ink-muted">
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
						class="w-16 rounded-md border border-line-strong bg-canvas px-1.5 py-0.5 font-mono text-xs text-ink tabular-nums focus:border-accent focus:outline-none"
					/>
					<span>px</span>
				</label>
			</div>

			{#if canvasResult}
				<div
					class="flex items-center gap-1.5 rounded-lg bg-success-soft px-3 py-2 font-mono text-[11px] text-success tabular-nums"
				>
					<CheckCircle2 class="h-3.5 w-3.5 shrink-0" />
					Smart Canvas tersimpan: {canvasResult.width}×{canvasResult.height} ·
					{formatBytes(canvasResult.outputBytes)}
				</div>
			{/if}
		</div>
	{:else}
		<!-- AI Image Upscaler & Restoration -->
		<div class="space-y-3 text-ink-secondary">
			<div class="flex flex-wrap items-center gap-4">
				<label class="inline-flex items-center gap-2">
					<span class="text-ink-muted">Skala</span>
					<select
						aria-label="Faktor upscale AI"
						value={options.upscale.scale}
						onchange={(e) =>
							onChangeOptions({
								...options,
								upscale: { ...options.upscale, scale: e.currentTarget.value as UpscaleFactor }
							})}
						class="rounded-md border border-line-strong bg-canvas px-2 py-1 font-mono text-xs text-ink focus:border-accent focus:outline-none"
					>
						<option value="2">2x Restorasi</option>
						<option value="4">4x Ultra Detail</option>
					</select>
				</label>

				<label class="inline-flex items-center gap-2">
					<span class="text-ink-muted">Model</span>
					<select
						aria-label="Model Real-ESRGAN"
						value={options.upscale.modelName}
						onchange={(e) =>
							onChangeOptions({
								...options,
								upscale: { ...options.upscale, modelName: e.currentTarget.value }
							})}
						class="rounded-md border border-line-strong bg-canvas px-2 py-1 font-mono text-xs text-ink focus:border-accent focus:outline-none"
					>
						<option value="realesrgan-x4plus">realesrgan-x4plus (Foto)</option>
						<option value="realesrgan-x4plus-anime">realesrgan-x4plus-anime (Ilustrasi)</option>
					</select>
				</label>

				<label class="inline-flex items-center gap-2">
					<span class="text-ink-muted">Tile VRAM</span>
					<select
						aria-label="Ukuran tile VRAM-safe"
						value={options.upscale.tileSize}
						onchange={(e) =>
							onChangeOptions({
								...options,
								upscale: { ...options.upscale, tileSize: Number(e.currentTarget.value) }
							})}
						class="rounded-md border border-line-strong bg-canvas px-2 py-1 font-mono text-xs text-ink tabular-nums focus:border-accent focus:outline-none"
					>
						<option value={128}>128 px (VRAM rendah)</option>
						<option value={256}>256 px (Aman)</option>
						<option value={400}>400 px (VRAM 8GB+)</option>
						<option value={512}>512 px (VRAM 12GB+)</option>
					</select>
				</label>

				{#if runtime}
					<span
						class="rounded-md px-2 py-0.5 font-mono text-[10px] {runtime.upscaler.available
							? 'bg-success-soft text-success'
							: 'bg-warn-soft text-warn'}"
					>
						Upscaler: {runtime.upscaler.available ? 'Siap' : 'Opsional'}
					</span>
				{/if}
			</div>

			<label class="flex items-center gap-2 text-ink-muted">
				<span class="shrink-0 text-[11px]">Path Real-ESRGAN (Opsional)</span>
				<input
					type="text"
					placeholder="Otomatis (sidecar / PATH)"
					value={options.upscale.customBinaryPath}
					onchange={(e) =>
						onChangeOptions({
							...options,
							upscale: { ...options.upscale, customBinaryPath: e.currentTarget.value.trim() }
						})}
					class="w-72 max-w-full rounded-md border border-line bg-canvas px-2.5 py-1 font-mono text-[11px] text-ink placeholder:text-ink-muted focus:border-accent focus:outline-none"
				/>
			</label>
		</div>
	{/if}
</div>
