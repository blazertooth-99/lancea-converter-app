<script lang="ts">
	import { ShieldCheck, Lock, Scale } from 'lucide-svelte';

	const components = [
		{ name: 'Tauri v2 & Tokio', license: 'MIT / Apache-2.0', role: 'Desktop shell, path-only IPC & async worker pools' },
		{ name: 'Svelte 5 & SvelteKit', license: 'MIT', role: 'Static SPA UI (ssr=false, Zero-DB)' },
		{ name: 'OxiPNG / MozJPEG / vtracer / resvg', license: 'MIT / BSD / MPL-2.0', role: 'Web raster optimization & vector conversion' },
		{ name: 'EmbedPDF & Typst', license: 'Apache-2.0', role: 'Offline WASM PDF editor & native Markdown -> PDF' },
		{ name: 'QPDF / pdfcpu / Tesseract / ort', license: 'Apache-2.0 / MIT', role: 'PDF toolkit & Dual Offline OCR (ONNX Runtime)' },
		{ name: 'FFmpeg (LGPL Sidecar)', license: 'LGPL-2.1+', role: 'Video/audio transcoding via isolated externalBin process' },
		{ name: 'libvips / libheif / LibRaw (rawler) / Exiv2', license: 'LGPL-2.1+ / GPLv2-free / BSD', role: 'Dynamic-linked image, HEIC, RAW & lossless APP1 metadata' },
		{ name: 'LibreOffice Headless', license: 'MPL-2.0', role: 'External office document conversion with isolated profile' }
	];
</script>

<div class="space-y-4 text-xs">
	<div class="flex flex-wrap items-center justify-between gap-2 rounded-md border border-zinc-800 bg-zinc-900/60 p-3">
		<div>
			<div class="text-sm font-semibold text-zinc-100">Lancea Converter v1.0.0</div>
			<div class="text-[11px] text-zinc-400">
				Offline Desktop Converter Personal Assist · Zero Cloud Telemetry · Zero-DB
			</div>
		</div>
		<span class="inline-flex items-center gap-1.5 rounded border border-emerald-500/35 bg-emerald-950/40 px-2.5 py-1 font-mono text-[10px] text-emerald-300">
			<ShieldCheck class="h-3.5 w-3.5" />
			Zero GPL/AGPL Verified
		</span>
	</div>

	<!-- Offline CSP Audit Box -->
	<div class="space-y-1.5 rounded-md border border-zinc-800 bg-zinc-950/70 p-3">
		<div class="flex items-center gap-1.5 font-medium text-zinc-200">
			<Lock class="h-3.5 w-3.5 text-emerald-400" />
			<span>Audit Kebijakan Offline CSP</span>
		</div>
		<p class="text-[11px] leading-relaxed text-zinc-400">
			WebView dikunci dengan Content Security Policy ketat (`default-src 'self'`, `object-src 'none'`).
			Seluruh aset, font, dan preview lokal dialirkan lewat `lancea-preview://` tanpa request jaringan
			eksternal. Satu-satunya akses HTTPS dilakukan oleh backend Rust (`reqwest`) hanya saat pengguna
			menekan unduh model di Offline AI Model Manager dengan verifikasi SHA-256 wajib.
		</p>
	</div>

	<!-- Third-Party Licenses Summary -->
	<div class="space-y-2">
		<div class="flex items-center gap-1.5 font-medium text-zinc-200">
			<Scale class="h-3.5 w-3.5 text-emerald-400" />
			<span>Atribusi Komponen & Kepatuhan LGPL/Sidecar</span>
		</div>
		<div class="max-h-52 space-y-1.5 overflow-y-auto pr-1">
			{#each components as item}
				<div class="flex items-start justify-between gap-3 rounded border border-zinc-800/90 bg-zinc-950/60 px-3 py-2">
					<div class="min-w-0">
						<div class="font-medium text-zinc-200">{item.name}</div>
						<div class="text-[11px] text-zinc-500">{item.role}</div>
					</div>
					<span class="shrink-0 rounded border border-zinc-800 bg-zinc-900 px-1.5 py-0.5 font-mono text-[10px] text-zinc-300">
						{item.license}
					</span>
				</div>
			{/each}
		</div>
	</div>
</div>
