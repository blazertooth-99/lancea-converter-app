import type { FeatureDomainConfig } from '../photo';

export const WEB_FEATURE: FeatureDomainConfig = {
	id: 'web',
	label: 'Web',
	shortDescription: 'WebP, AVIF, JXL, MozJPEG, OxiPNG/PNG8, SVG <-> Raster, srcset & Icon Pack',
	acceptedExtensions: [
		'png',
		'jpg',
		'jpeg',
		'heic',
		'heif',
		'bmp',
		'tiff',
		'tif',
		'gif',
		'webp',
		'jxl',
		'svg'
	],
	defaultTargetFormat: 'webp',
	targetFormats: ['webp', 'avif', 'jxl', 'jpg', 'png', 'tiff', 'heic', 'svg'],
	pool: 'cpu'
};
