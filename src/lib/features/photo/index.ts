export interface FeatureDomainConfig {
	id: 'photo' | 'web' | 'doc' | 'ai' | 'video';
	label: string;
	shortDescription: string;
	acceptedExtensions: string[];
	defaultTargetFormat: string;
	targetFormats: string[];
	pool: 'cpu' | 'gpu_ai';
}

export const PHOTO_FEATURE: FeatureDomainConfig = {
	id: 'photo',
	label: 'Fotografi',
	shortDescription: 'RAW, HEIC, JPEG, PNG, TIFF & lossless archival optimization',
	acceptedExtensions: ['jpg', 'jpeg', 'png', 'tiff', 'tif', 'heic', 'heif', 'bmp', 'dng', 'raw'],
	defaultTargetFormat: 'avif',
	targetFormats: ['avif', 'webp', 'jpg', 'png', 'jxl'],
	pool: 'cpu'
};
