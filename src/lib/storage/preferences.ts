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
	presets: DEFAULT_PRESETS,
	watchRules: [],
	theme: 'light'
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

export async function deletePreset(presetId: string): Promise<AppPreferences> {
	const prefs = await loadPreferences();
	prefs.presets = prefs.presets.filter((p) => p.id !== presetId);
	if (prefs.presets.length === 0) {
		prefs.presets = structuredClone(DEFAULT_PRESETS);
	}
	await savePreferences(prefs);
	return prefs;
}

export function exportPresetsJson(presets: ConversionPreset[]): string {
	return JSON.stringify(
		{
			schema: 'lancea-presets/v1',
			exportedAt: new Date().toISOString(),
			presets
		},
		null,
		2
	);
}

export function parseImportedPresetsJson(rawJson: string): ConversionPreset[] {
	const parsed = JSON.parse(rawJson) as unknown;
	const candidates = Array.isArray(parsed)
		? parsed
		: parsed && typeof parsed === 'object' && 'presets' in parsed && Array.isArray(parsed.presets)
			? parsed.presets
			: null;

	if (!candidates) {
		throw new Error('Format JSON preset tidak valid (harus berisi array presets).');
	}

	const validCategories = new Set(['photo', 'web', 'video', 'doc', 'ai']);
	const validated: ConversionPreset[] = [];

	for (const entry of candidates) {
		if (!entry || typeof entry !== 'object') continue;
		const item = entry as Partial<ConversionPreset>;
		if (
			typeof item.id !== 'string' ||
			!item.id.trim() ||
			typeof item.name !== 'string' ||
			!item.name.trim() ||
			typeof item.category !== 'string' ||
			!validCategories.has(item.category) ||
			typeof item.targetFormat !== 'string' ||
			!item.targetFormat.trim() ||
			!item.compressionMode ||
			typeof item.compressionMode !== 'object'
		) {
			throw new Error('Ada entri preset yang tidak memiliki field wajib (id, name, category, targetFormat, compressionMode).');
		}
		validated.push({
			id: item.id.trim(),
			name: item.name.trim(),
			category: item.category,
			targetFormat: item.targetFormat.trim().toLowerCase(),
			compressionMode: item.compressionMode,
			outputSuffix: typeof item.outputSuffix === 'string' && item.outputSuffix.trim() ? item.outputSuffix.trim() : '_lancea'
		});
	}

	if (validated.length === 0) {
		throw new Error('Tidak ada preset valid di dalam file JSON.');
	}

	return validated;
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
		presets: partial.presets && partial.presets.length > 0 ? partial.presets : DEFAULT_PRESETS,
		watchRules: Array.isArray(partial.watchRules) ? partial.watchRules : [],
		theme: partial.theme === 'dark' || partial.theme === 'light' ? partial.theme : 'light'
	};
}
