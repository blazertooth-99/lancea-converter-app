<script lang="ts">
	import { ShieldCheck, Lock, Scale } from 'lucide-svelte';

	const components = [
		{
			name: 'Tauri v2 & Tokio',
			license: 'MIT / Apache-2.0',
			role: 'Desktop shell, path-only IPC & async worker pools'
		},
		{
			name: 'Svelte 5 & SvelteKit',
			license: 'MIT',
			role: 'Static SPA UI (ssr=false, Zero-DB)'
		},
		{
			name: 'OxiPNG / MozJPEG / vtracer / resvg',
			license: 'MIT / BSD / MPL-2.0',
			role: 'Web raster optimization & vector conversion'
		},
		{
			name: 'EmbedPDF & Typst',
			license: 'Apache-2.0',
			role: 'Offline WASM PDF editor & native Markdown → PDF'
		},
		{
			name: 'QPDF / pdfcpu / Tesseract / ort',
			license: 'Apache-2.0 / MIT',
			role: 'PDF toolkit & Dual Offline OCR (ONNX Runtime)'
		},
		{
			name: 'FFmpeg (LGPL Sidecar)',
			license: 'LGPL-2.1+',
			role: 'Video/audio transcoding via isolated externalBin process'
		},
		{
			name: 'libvips / libheif / LibRaw (rawler) / Exiv2',
			license: 'LGPL-2.1+ / GPLv2-free / BSD',
			role: 'Dynamic-linked image, HEIC, RAW & lossless APP1 metadata'
		},
		{
			name: 'LibreOffice Headless',
			license: 'MPL-2.0',
			role: 'External office document conversion with isolated profile'
		}
	];
</script>

<div class="space-y-4 text-xs">
	<div
		class="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-line bg-canvas p-3.5"
	>
		<div>
			<div class="text-sm font-semibold text-ink">Lancea Converter v1.0.0</div>
			<div class="mt-0.5 text-[11px] text-ink-muted">
				Konverter Desktop Offline · Zero Cloud Telemetry · Zero-DB
			</div>
		</div>
		<span
			class="inline-flex items-center gap-1.5 rounded-full bg-success-soft px-2.5 py-1 font-mono text-[10px] font-medium text-success"
		>
			<ShieldCheck class="h-3.5 w-3.5" />
			Zero GPL/AGPL Verified
		</span>
	</div>

	<!-- Offline CSP Audit Box -->
	<div class="space-y-1.5 rounded-xl border border-line bg-canvas p-3.5">
		<div class="flex items-center gap-1.5 font-medium text-ink">
			<Lock class="h-3.5 w-3.5 text-accent" />
			<span>Kebijakan Keamanan Offline (CSP)</span>
		</div>
		<p class="text-[11px] leading-relaxed text-ink-secondary">
			WebView dikunci dengan Content Security Policy ketat (`default-src 'self'`, `object-src 'none'`).
			Seluruh aset, font, dan preview lokal diproses langsung dari disk tanpa request jaringan
			eksternal. Akses HTTPS hanya digunakan oleh backend Rust saat Anda mengunduh model di Offline
			AI Model Manager dengan verifikasi SHA-256 wajib.
		</p>
	</div>

	<!-- Third-Party Licenses Summary -->
	<div class="space-y-2">
		<div class="flex items-center gap-1.5 font-medium text-ink">
			<Scale class="h-3.5 w-3.5 text-accent" />
			<span>Atribusi Komponen & Kepatuhan LGPL/Sidecar</span>
		</div>
		<div class="max-h-52 divide-y divide-line overflow-y-auto rounded-xl border border-line bg-canvas">
			{#each components as item}
				<div class="flex items-start justify-between gap-3 px-3.5 py-2.5">
					<div class="min-w-0">
						<div class="font-medium text-ink">{item.name}</div>
						<div class="text-[11px] text-ink-muted">{item.role}</div>
					</div>
					<span
						class="shrink-0 rounded-md bg-surface-subtle px-2 py-0.5 font-mono text-[10px] text-ink-secondary"
					>
						{item.license}
					</span>
				</div>
			{/each}
		</div>
	</div>
</div>
