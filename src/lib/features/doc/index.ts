import type { FeatureDomainConfig } from '../photo';

export const DOC_FEATURE: FeatureDomainConfig = {
	id: 'doc',
	label: 'Dokumen',
	shortDescription: 'LibreOffice Headless, Typst MD → PDF, Dual Offline OCR & PDF Table Extractor',
	acceptedExtensions: [
		'docx',
		'doc',
		'odt',
		'rtf',
		'txt',
		'html',
		'htm',
		'md',
		'pdf',
		'xlsx',
		'xls',
		'ods',
		'csv',
		'tsv',
		'pptx',
		'ppt',
		'odp'
	],
	defaultTargetFormat: 'pdf',
	targetFormats: [
		'pdf',
		'docx',
		'odt',
		'rtf',
		'txt',
		'html',
		'epub',
		'xlsx',
		'ods',
		'csv',
		'png',
		'jpg',
		'webp'
	],
	pool: 'cpu'
};
