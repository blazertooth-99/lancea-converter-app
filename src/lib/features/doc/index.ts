import type { FeatureDomainConfig } from '../photo';

export const DOC_FEATURE: FeatureDomainConfig = {
	id: 'doc',
	label: 'Dokumen',
	shortDescription: 'PDF compression, Markdown/HTML & office document export',
	acceptedExtensions: ['pdf', 'docx', 'md', 'html', 'txt', 'csv', 'json'],
	defaultTargetFormat: 'pdf',
	targetFormats: ['pdf', 'md', 'html', 'txt'],
	pool: 'cpu'
};
