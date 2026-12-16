import { isTauri } from '@tauri-apps/api/core';
import { load, type Store } from '@tauri-apps/plugin-store';
import type { AppPreferences, ConversionPreset } from '$lib/types/job';

const STORE_FILENAME = 'lancea-preferences.json';
const PREFS_KEY = 'app_preferences';
const BROWSER_FALLBACK_KEY = 'lancea_preferences_v1';

export const DEFAULT_PRESETS: ConversionPreset[] = [
	{
		id: 'photo-archival-avif',
		name: 'Photo Archival (AVIF Q84)',
		category: 'photo',
		targetFormat: 'avif',
		compressionMode: { mode: 'visuallyLossless', quality: 84 },
		outputSuffix: '_opt'
	},
	{
		id: 'web-fast-webp',
		name: 'Web Fast Delivery (WebP Q80)',
		category: 'web',
		targetFormat: 'webp',
		compressionMode: { mode: 'visuallyLossless', quality: 80 },
		outputSuffix: '_web'
	},
	{
		id: 'video-visually-lossless-mp4',
		name: 'Video Visually Lossless (MP4 CRF 18)',
		category: 'video',
		targetFormat: 'mp4',
		compressionMode: { mode: 'visuallyLossless', quality: 84 },
		outputSuffix: '_h264'
	},
	{
		id: 'video-web-25mb',
		name: 'Video Target Web (< 25 MB 2-Pass)',
		category: 'video',
		targetFormat: 'mp4',
		compressionMode: { mode: 'targetSize', targetBytes: 25 * 1024 * 1024 },
		outputSuffix: '_25mb'
	},
	{
		id: 'doc-compact-pdf',
		name: 'Document Compact (< 2 MB)',
		category: 'doc',
		targetFormat: 'pdf',
		compressionMode: { mode: 'targetSize', targetBytes: 2 * 1024 * 1024 },
		outputSuffix: '_compact'
	},
	{
		id: 'ai-lossless-png',
		name: 'AI Studio Lossless PNG',
		category: 'ai',
		targetFormat: 'png',
		compressionMode: { mode: 'lossless' },
		outputSuffix: '_ai'
	}
];

export const DEFAULT_PREFERENCES: AppPreferences = {
	activeCategory: 'photo',
	outputSuffix: '_lancea',
	defaultCompressionMode: { mode: 'visuallyLossless', quality: 84 },
	targetFormatByCategory: {
		photo: 'avif',
		web: 'webp',
		video: 'mp4',
		doc: 'pdf',
		ai: 'png'
	},
	presets: DEFAULT_PRESETS
};

let storeInstance: Store | null = null;

async function getTauriStore(): Promise<Store | null> {
	if (!isTauri()) return null;
	if (!storeInstance) {
		storeInstance = await load(STORE_FILENAME, { autoSave: true });
	}
	return storeInstance;
}

export async function loadPreferences(): Promise<AppPreferences> {
	try {
		const store = await getTauriStore();
		if (store) {
			const saved = await store.get<AppPreferences>(PREFS_KEY);
			if (saved) {
				return mergeDefaults(saved);
			}
			await store.set(PREFS_KEY, DEFAULT_PREFERENCES);
			await store.save();
			return structuredClone(DEFAULT_PREFERENCES);
		}

		if (typeof localStorage !== 'undefined') {
			const raw = localStorage.getItem(BROWSER_FALLBACK_KEY);
			if (raw) {
				return mergeDefaults(JSON.parse(raw) as Partial<AppPreferences>);
			}
		}
	} catch (err) {
		console.error('[preferences] Failed to load preferences:', err);
	}

	return structuredClone(DEFAULT_PREFERENCES);
}

export async function savePreferences(prefs: AppPreferences): Promise<void> {
	const store = await getTauriStore();
	if (store) {
		await store.set(PREFS_KEY, prefs);
		await store.save();
		return;
	}

	if (typeof localStorage !== 'undefined') {
		localStorage.setItem(BROWSER_FALLBACK_KEY, JSON.stringify(prefs));
	}
}

export async function upsertPreset(preset: ConversionPreset): Promise<AppPreferences> {
	const prefs = await loadPreferences();
	const idx = prefs.presets.findIndex((p) => p.id === preset.id);
	if (idx >= 0) {
		prefs.presets[idx] = preset;
	} else {
		prefs.presets.push(preset);
	}
	await savePreferences(prefs);
	return prefs;
}

function mergeDefaults(partial: Partial<AppPreferences>): AppPreferences {
	return {
		activeCategory: partial.activeCategory ?? DEFAULT_PREFERENCES.activeCategory,
		outputSuffix: partial.outputSuffix ?? DEFAULT_PREFERENCES.outputSuffix,
		defaultCompressionMode:
			partial.defaultCompressionMode ?? structuredClone(DEFAULT_PREFERENCES.defaultCompressionMode),
		targetFormatByCategory: {
			...DEFAULT_PREFERENCES.targetFormatByCategory,
			...(partial.targetFormatByCategory ?? {})
		},
		presets: partial.presets && partial.presets.length > 0 ? partial.presets : DEFAULT_PRESETS
	};
}
