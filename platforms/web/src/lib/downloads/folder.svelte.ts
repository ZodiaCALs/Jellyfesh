// The downloads folder in Jellyfesh Web (ADR-0034 §4). Where the browser has the File System Access
// API's folder picker (Chrome and Edge on a computer), the person may choose a folder: songs are
// then saved in it, in the folders their names make, with their .lrc and cover files beside them.
// The folder's handle is kept in IndexedDB. The browser keeps its permission as far as it allows
// (Chrome's "Allow on every visit", or an installed app); otherwise the next Download asks again
// during its click, before anything is fetched. Without a folder, or where the browser has no
// picker, songs go to the browser's own downloads. The Download sheet (ADR-0041) may pick a folder
// for one download: it is kept only when the person keeps the sheet's choices.

/** The part of a folder handle the downloads use: a FileSystemDirectoryHandle, or a test's. */
export interface Folder {
  readonly kind: 'directory';
  readonly name: string;
  getDirectoryHandle(name: string, options?: { create?: boolean }): Promise<Folder>;
  getFileHandle(name: string, options?: { create?: boolean }): Promise<FolderFile>;
  values(): AsyncIterable<{ readonly kind: 'file' | 'directory'; readonly name: string }>;
}

/** A file in a folder, written as a whole. */
export interface FolderFile {
  createWritable(): Promise<{ write(data: Blob): Promise<void>; close(): Promise<void>; abort(): Promise<void> }>;
}

/** Whether the folder may be written to now ('prompt': the browser asks during a click). */
export type FolderPermission = 'granted' | 'prompt' | 'denied';

type DirectoryPicker = (options?: { id?: string; mode?: 'read' | 'readwrite'; startIn?: string }) => Promise<Folder>;

interface PermissionCalls {
  queryPermission?(descriptor: { mode: 'readwrite' }): Promise<PermissionState>;
  requestPermission?(descriptor: { mode: 'readwrite' }): Promise<PermissionState>;
}

const DB = 'jellyfesh-downloads';
const STORE = 'folder';
const KEY = 'folder';

function picker(): DirectoryPicker | null {
  const pick = (globalThis as unknown as { showDirectoryPicker?: DirectoryPicker }).showDirectoryPicker;
  return typeof pick === 'function' ? pick : null;
}

function request<T>(req: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

async function database(): Promise<IDBDatabase> {
  const open = indexedDB.open(DB, 1);
  open.onupgradeneeded = () => {
    if (!open.result.objectStoreNames.contains(STORE)) open.result.createObjectStore(STORE);
  };
  const db = await request(open);
  db.onversionchange = () => db.close();
  return db;
}

/** The folder kept from an earlier visit, if any (nothing when the browser keeps no storage). */
async function kept(): Promise<Folder | null> {
  try {
    const db = await database();
    try {
      const found = await request(db.transaction(STORE).objectStore(STORE).get(KEY));
      return (found as Folder | undefined) ?? null;
    } finally {
      db.close();
    }
  } catch {
    return null;
  }
}

/** Keeps the folder for later visits (null forgets it); kept for this visit only if that fails. */
async function keep(folder: Folder | null): Promise<void> {
  try {
    const db = await database();
    try {
      const tx = db.transaction(STORE, 'readwrite');
      const store = tx.objectStore(STORE);
      if (folder) store.put(folder, KEY);
      else store.delete(KEY);
      await new Promise<void>((resolve, reject) => {
        tx.oncomplete = () => resolve();
        tx.onerror = () => reject(tx.error);
      });
    } finally {
      db.close();
    }
  } catch {
    // Storage blocked: the folder stays for this visit.
  }
}

/** The folder's permission as the browser answers now; an API without permissions counts as granted. */
async function query(folder: Folder): Promise<FolderPermission> {
  const calls = folder as unknown as PermissionCalls;
  if (typeof calls.queryPermission !== 'function') return 'granted';
  try {
    return (await calls.queryPermission({ mode: 'readwrite' })) as FolderPermission;
  } catch {
    return 'denied';
  }
}

/** Asks the browser for the permission (it shows its prompt only during a click). */
async function ask(folder: Folder): Promise<FolderPermission> {
  const calls = folder as unknown as PermissionCalls;
  if (typeof calls.requestPermission !== 'function') return query(folder);
  try {
    return (await calls.requestPermission({ mode: 'readwrite' })) as FolderPermission;
  } catch {
    return 'denied';
  }
}

export class DownloadsFolder {
  /** Whether this browser can save into a chosen folder. */
  readonly supported = picker() !== null;
  folder = $state.raw<Folder | null>(null);
  permission = $state<FolderPermission | null>(null);
  /** Settles once the kept folder is read. */
  readonly restored: Promise<void>;

  constructor() {
    this.restored = this.supported ? this.restore() : Promise.resolve();
  }

  /** The folder's name, for Settings › Downloads. */
  get name(): string | null {
    return this.folder?.name ?? null;
  }

  private async restore() {
    const folder = await kept();
    if (!folder) return;
    this.folder = folder;
    this.permission = await query(folder);
  }

  /** A folder to read and write, from the browser's picker; null when the person cancelled. */
  async pick(): Promise<Folder | null> {
    const pick = picker();
    if (!pick) return null;
    try {
      return await pick({ id: 'jellyfesh-downloads', mode: 'readwrite', startIn: 'music' });
    } catch (error) {
      if ((error as DOMException).name === 'AbortError') return null;
      throw error;
    }
  }

  /** Choose Folder… and Change…: a folder to read and write; false when the person cancelled. */
  async choose(): Promise<boolean> {
    const folder = await this.pick();
    if (!folder) return false;
    await this.use(folder);
    return true;
  }

  /** Makes `folder` the downloads folder, kept for later visits; null uses the browser's downloads. */
  async use(folder: Folder | null): Promise<void> {
    this.folder = folder;
    this.permission = folder ? await query(folder) : null;
    await keep(folder);
  }

  /** Use Browser Downloads: the folder is forgotten. */
  async forget(): Promise<void> {
    await this.use(null);
  }

  /**
   * The folder to save in, asking for its permission if the browser wants that: call it first thing
   * in a click, while the browser lets the page ask. Null saves through the browser instead.
   */
  async ready(): Promise<Folder | null> {
    await this.restored;
    const folder = this.folder;
    if (!folder) return null;
    const permission = await this.allowed(folder);
    if (this.folder === folder) this.permission = permission;
    return permission === 'granted' ? folder : null;
  }

  /** The same for a folder the Download sheet chose for one download. */
  async readyFor(folder: Folder): Promise<Folder | null> {
    return (await this.allowed(folder)) === 'granted' ? folder : null;
  }

  private async allowed(folder: Folder): Promise<FolderPermission> {
    const permission = await query(folder);
    return permission === 'prompt' ? ask(folder) : permission;
  }
}
