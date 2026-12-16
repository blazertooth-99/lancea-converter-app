import type { LocalEngineConfig } from '@embedpdf/viewer-svelte';

/**
 * Local fallback fonts bundled in `static/fonts/` (Apache-2.0 / SIL OFL).
 * Strictly zero external CDN URLs — enforces 100% offline compliance under strict Tauri CSP.
 */
export const OFFLINE_FALLBACK_FONTS: NonNullable<LocalEngineConfig['fallbackFonts']> = [
	{
		key: 'lancea-noto-arabic-regular',
		familyName: 'NotoNaskhArabic',
		weight: 400,
		italic: false,
		url: '/fonts/NotoNaskhArabic-Regular.ttf'
	},
	{
		key: 'lancea-noto-arabic-bold',
		familyName: 'NotoNaskhArabic',
		weight: 700,
		italic: false,
		url: '/fonts/NotoNaskhArabic-Bold.ttf'
	},
	{
		key: 'lancea-noto-hebrew-regular',
		familyName: 'NotoSansHebrew',
		weight: 400,
		italic: false,
		url: '/fonts/NotoSansHebrew-Regular.ttf'
	},
	{
		key: 'lancea-noto-hebrew-bold',
		familyName: 'NotoSansHebrew',
		weight: 700,
		italic: false,
		url: '/fonts/NotoSansHebrew-Bold.ttf'
	}
];

export const OFFLINE_SIGNATURE_FONT_URLS = [
	'/fonts/Allura-Regular.ttf',
	'/fonts/Caveat-Regular.ttf',
	'/fonts/GreatVibes-Regular.ttf'
] as const;

/**
 * Enables all required interactive PDF editing features:
 * free text, highlight, underline, ink/coloring, shapes, stamps, comments/sticky notes,
 * drawn/typed/image signatures, and permanent redaction (rewrite mode).
 */
export const EMBEDPDF_OFFLINE_FEATURES = {
	annotations: true,
	shapes: true,
	stamps: true,
	comments: true,
	signatures: true,
	redaction: true,
	pages: true,
	forms: true,
	search: true,
	text: true,
	thumbnails: true,
	outline: true,
	documents: true
} as const;

/**
 * Local WASM engine config:
 * - Serves fallback fonts strictly from `/fonts/` (no external CDN)
 * - `signedDocumentPolicy: 'protect'` enforces incremental save to preserve existing digital signatures
 */
export const EMBEDPDF_OFFLINE_ENGINE: LocalEngineConfig = {
	fallbackFonts: OFFLINE_FALLBACK_FONTS,
	defaultFallbackFonts: false,
	signedDocumentPolicy: 'protect'
};
