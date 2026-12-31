import { invoke, isTauri } from "@tauri-apps/api/core";
import { normalizeAssetQueryV1, stableAssetIds } from "./query";
import { emptyAssetFilter, type AssetQueryV1, type ViewMode } from "./types";

export const SESSION_STORAGE_KEY = "photo-organizer-session-v1";

export type SessionRoot =
  | { kind: "source"; identityKey: string }
  | { kind: "all" }
  | { kind: "favorites" }
  | { kind: "collection"; collectionId: number };

export interface PhotoSession {
  version: 1;
  catalogId: string;
  root: SessionRoot;
  query: AssetQueryV1;
  viewMode: ViewMode;
  activeAssetId: number | null;
  selectedAssetIds: number[];
  gridScrollTop: number;
}

function parsePhotoSession(value: Partial<PhotoSession> | null): PhotoSession | null {
  try {
    if (!value || value.version !== 1 || typeof value.catalogId !== "string" || !value.root ||
      !["source", "all", "favorites", "collection"].includes(value.root.kind) ||
      !value.query || !value.query.filter || !Array.isArray(value.selectedAssetIds) ||
      !["grid", "single"].includes(value.viewMode ?? "")) return null;
    return {
      ...value,
      query: normalizeAssetQueryV1({ ...value.query, filter: { ...emptyAssetFilter, ...value.query.filter } }),
      selectedAssetIds: stableAssetIds(value.selectedAssetIds),
      activeAssetId: Number.isSafeInteger(value.activeAssetId) && (value.activeAssetId ?? 0) > 0 ? value.activeAssetId! : null,
      gridScrollTop: Number.isFinite(value.gridScrollTop) ? Math.max(0, value.gridScrollTop ?? 0) : 0,
    } as PhotoSession;
  } catch {
    return null;
  }
}

/** The old WebView value remains available until its native copy is committed. */
export function readPhotoSession(): PhotoSession | null {
  try {
    const raw = window.localStorage.getItem(SESSION_STORAGE_KEY);
    return raw ? parsePhotoSession(JSON.parse(raw) as Partial<PhotoSession>) : null;
  } catch {
    return null;
  }
}

export function writePhotoSession(session: PhotoSession): boolean {
  try {
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(session));
    return true;
  } catch {
    return false;
  }
}

export interface OpenPhotoSession {
  session: PhotoSession | null;
  writerToken: string;
  recovered: boolean;
  warning: string | null;
}

export async function openPersistentPhotoSession(catalogId: string): Promise<OpenPhotoSession> {
  if (!isTauri()) {
    return { session: readPhotoSession(), writerToken: "browser", recovered: false, warning: null };
  }
  const result = await invoke<OpenPhotoSession>("open_photo_session", { catalogId });
  if (result.session) {
    const parsed = parsePhotoSession(result.session);
    if (!parsed || parsed.catalogId !== catalogId) throw new Error("已保存的会话格式无效。");
    return { ...result, session: parsed };
  }
  // Migration is scoped to the same catalog and is committed by the normal save path.
  const legacy = readPhotoSession();
  return { ...result, session: legacy?.catalogId === catalogId ? legacy : null };
}

export async function savePersistentPhotoSession(
  session: PhotoSession,
  writerToken: string,
  revision: number,
): Promise<boolean> {
  if (!isTauri()) {
    if (!writePhotoSession(session)) throw new Error("无法写入本地会话。");
    return true;
  }
  const saved = await invoke<boolean>("save_photo_session", {
    catalogId: session.catalogId, writerToken, revision, session,
  });
  if (saved) {
    // A failed cleanup must not turn a successful native save into an error.
    try {
      if (readPhotoSession()?.catalogId === session.catalogId) window.localStorage.removeItem(SESSION_STORAGE_KEY);
    } catch {}
  }
  return saved;
}
