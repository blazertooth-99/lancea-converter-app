export interface FeatureDomainConfig {
	id: 'photo' | 'web' | 'doc' | 'ai' | 'video';
	label: string;
	shortDescription: string;
	acceptedExtensions: string[];
	defaultTargetFormat: string;
	targetFormats: string[];
	pool: 'cpu' | 'gpu_ai';
}

export const RAW_EXTENSIONS = ['arw', 'cr2', 'cr3', 'nef', 'raf', 'dng', 'orf', 'rw2', 'pef', 'iiq'];

export const PHOTO_FEATURE: FeatureDomainConfig = {
	id: 'photo',
	label: 'Fotografi',
	shortDescription: 'RAW lintas merek (ARW/CR3/NEF/RAF/DNG), ICC/WB, TIFF 16-bit & Exiv2 Privacy',
	acceptedExtensions: [
		...RAW_EXTENSIONS,
		'jpg',
		'jpeg',
		'png',
		'tiff',
		'tif',
		'heic',
		'heif',
		'webp',
		'jxl'
	],
	defaultTargetFormat: 'avif',
	targetFormats: ['jpg', 'png', 'tiff', 'webp', 'avif', 'jxl', 'heic'],
	pool: 'cpu'
};
