import type { FeatureDomainConfig } from '../photo';

export const VIDEO_INPUT_EXTENSIONS = ['mp4', 'mkv', 'mov', 'avi', 'mts', 'm2ts', 'webm', 'flv'];
export const VIDEO_OUTPUT_FORMATS = ['mp4', 'mkv', 'mov', 'webm', 'gif', 'webp'];
export const AUDIO_OUTPUT_FORMATS = ['mp3', 'aac', 'wav', 'flac', 'opus'];
export const FRAME_OUTPUT_FORMATS = ['jpg'];

export const VIDEO_FEATURE: FeatureDomainConfig = {
	id: 'video',
	label: 'Video & Audio',
	shortDescription: 'Transcode video & audio lokal dengan akselerasi hardware',
	acceptedExtensions: VIDEO_INPUT_EXTENSIONS,
	defaultTargetFormat: 'mp4',
	targetFormats: [...VIDEO_OUTPUT_FORMATS, ...AUDIO_OUTPUT_FORMATS, ...FRAME_OUTPUT_FORMATS],
	pool: 'gpu_ai'
};
