import type { FeatureDomainConfig } from '../photo';

export const VIDEO_FEATURE: FeatureDomainConfig = {
	id: 'video',
	label: 'Video',
	shortDescription: 'Transcoding & bitrate-targeted video compression',
	acceptedExtensions: ['mp4', 'mov', 'mkv', 'webm', 'avi'],
	defaultTargetFormat: 'mp4',
	targetFormats: ['mp4', 'webm', 'mkv'],
	pool: 'cpu'
};
