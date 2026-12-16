import type { JobHistoryRecord, ThumbnailCacheRecord } from '$lib/types/job';

const DB_NAME = 'lancea-converter-db';
const DB_VERSION = 1;
const STORE_HISTORY = 'job_history';
const STORE_THUMBNAILS = 'thumbnail_cache';
const MAX_THUMBNAIL_ENTRIES = 200;

let dbPromise: Promise<IDBDatabase> | null = null;

function openDb(): Promise<IDBDatabase> {
	if (typeof indexedDB === 'undefined') {
		return Promise.reject(new Error('IndexedDB is unavailable in this environment'));
	}

	if (!dbPromise) {
		dbPromise = new Promise((resolve, reject) => {
			const req = indexedDB.open(DB_NAME, DB_VERSION);

			req.onupgradeneeded = () => {
				const db = req.result;
				if (!db.objectStoreNames.contains(STORE_HISTORY)) {
					const historyStore = db.createObjectStore(STORE_HISTORY, { keyPath: 'jobId' });
					historyStore.createIndex('completedAt', 'completedAt', { unique: false });
				}
				if (!db.objectStoreNames.contains(STORE_THUMBNAILS)) {
					const thumbStore = db.createObjectStore(STORE_THUMBNAILS, { keyPath: 'cacheKey' });
					thumbStore.createIndex('updatedAt', 'updatedAt', { unique: false });
				}
			};

			req.onsuccess = () => resolve(req.result);
			req.onerror = () => reject(req.error ?? new Error('Failed to open IndexedDB'));
		});
	}

	return dbPromise;
}

function txDone(tx: IDBTransaction): Promise<void> {
	return new Promise((resolve, reject) => {
		tx.oncomplete = () => resolve();
		tx.onerror = () => reject(tx.error ?? new Error('IndexedDB transaction failed'));
		tx.onabort = () => reject(tx.error ?? new Error('IndexedDB transaction aborted'));
	});
}

export async function recordJobHistory(record: JobHistoryRecord): Promise<void> {
	const db = await openDb();
	const tx = db.transaction(STORE_HISTORY, 'readwrite');
	tx.objectStore(STORE_HISTORY).put(record);
	await txDone(tx);
}

export async function listJobHistory(limit = 50): Promise<JobHistoryRecord[]> {
	const db = await openDb();
	return new Promise((resolve, reject) => {
		const tx = db.transaction(STORE_HISTORY, 'readonly');
		const index = tx.objectStore(STORE_HISTORY).index('completedAt');
		const records: JobHistoryRecord[] = [];
		const req = index.openCursor(null, 'prev');

		req.onsuccess = () => {
			const cursor = req.result;
			if (cursor && records.length < limit) {
				records.push(cursor.value as JobHistoryRecord);
				cursor.continue();
			} else {
				resolve(records);
			}
		};
		req.onerror = () => reject(req.error ?? new Error('Failed to query job history'));
	});
}

export async function clearJobHistory(): Promise<void> {
	const db = await openDb();
	const tx = db.transaction(STORE_HISTORY, 'readwrite');
	tx.objectStore(STORE_HISTORY).clear();
	await txDone(tx);
}

export async function getCachedThumbnail(cacheKey: string): Promise<ThumbnailCacheRecord | null> {
	const db = await openDb();
	return new Promise((resolve, reject) => {
		const tx = db.transaction(STORE_THUMBNAILS, 'readonly');
		const req = tx.objectStore(STORE_THUMBNAILS).get(cacheKey);
		req.onsuccess = () => resolve((req.result as ThumbnailCacheRecord | undefined) ?? null);
		req.onerror = () => reject(req.error ?? new Error('Failed to read thumbnail cache'));
	});
}

export async function putCachedThumbnail(entry: ThumbnailCacheRecord): Promise<void> {
	const db = await openDb();
	const tx = db.transaction(STORE_THUMBNAILS, 'readwrite');
	tx.objectStore(STORE_THUMBNAILS).put(entry);
	await txDone(tx);
	await pruneThumbnailCache(MAX_THUMBNAIL_ENTRIES);
}

export async function pruneThumbnailCache(maxEntries = MAX_THUMBNAIL_ENTRIES): Promise<void> {
	const db = await openDb();
	const tx = db.transaction(STORE_THUMBNAILS, 'readwrite');
	const store = tx.objectStore(STORE_THUMBNAILS);
	const index = store.index('updatedAt');

	await new Promise<void>((resolve, reject) => {
		const countReq = store.count();
		countReq.onerror = () => reject(countReq.error);
		countReq.onsuccess = () => {
			let excess = countReq.result - maxEntries;
			if (excess <= 0) {
				resolve();
				return;
			}

			const cursorReq = index.openCursor(null, 'next');
			cursorReq.onerror = () => reject(cursorReq.error);
			cursorReq.onsuccess = () => {
				const cursor = cursorReq.result;
				if (cursor && excess > 0) {
					cursor.delete();
					excess -= 1;
					cursor.continue();
				} else {
					resolve();
				}
			};
		};
	});

	await txDone(tx);
}
