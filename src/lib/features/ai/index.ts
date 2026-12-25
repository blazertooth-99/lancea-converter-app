import { RAW_EXTENSIONS, type FeatureDomainConfig } from '../photo';

export const AI_INPUT_EXTENSIONS = [
	'jpg',
	'jpeg',
	'png',
	'webp',
	'heic',
	'heif',
	'tiff',
	'tif',
	...RAW_EXTENSIONS
];

export const AI_FEATURE: FeatureDomainConfig = {
	id: 'ai',
	label: 'AI Studio',
	shortDescription: 'Hapus background & perbesar resolusi gambar secara lokal',
	acceptedExtensions: AI_INPUT_EXTENSIONS,
	defaultTargetFormat: 'png',
	targetFormats: ['png', 'webp', 'jpg'],
	pool: 'gpu_ai'
};
