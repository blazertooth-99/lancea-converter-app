import type { FeatureDomainConfig } from '../photo';

export const AI_FEATURE: FeatureDomainConfig = {
	id: 'ai',
	label: 'AI Studio',
	shortDescription: 'Local GPU-serialized upscaling, denoise & background removal',
	acceptedExtensions: ['png', 'jpg', 'jpeg', 'webp', 'tiff'],
	defaultTargetFormat: 'png',
	targetFormats: ['png', 'webp', 'avif'],
	pool: 'gpu_ai'
};
