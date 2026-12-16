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
	shortDescription:
		'Offline ONNX Background Removal (IS-Net, BiRefNet, BEN2), Smart Canvas & Real-ESRGAN 2x/4x',
	acceptedExtensions: AI_INPUT_EXTENSIONS,
	defaultTargetFormat: 'png',
	targetFormats: ['png', 'webp', 'jpg'],
	pool: 'gpu_ai'
};
