import { beforeEach, describe, expect, it, vi } from "vitest";
import { createAssetQueryV1 } from "./query";
import {
  openPersistentPhotoSession,
  readPhotoSession,
  savePersistentPhotoSession,
  writePhotoSession,
  type PhotoSession,
} from "./session";

const native = vi.hoisted(() => ({ invoke: vi.fn(), isTauri: vi.fn(() => true) }));
vi.mock("@tauri-apps/api/core", () => native);

const session: PhotoSession = {
  version: 1,
  catalogId: "catalog-a",
  root: { kind: "source", identityKey: "source-a" },
  query: createAssetQueryV1(4),
  viewMode: "single",
  activeAssetId: 240,
  selectedAssetIds: [240, 241],
  gridScrollTop: 8000,
};

beforeEach(() => {
  vi.clearAllMocks();
  window.localStorage.clear();
});

describe("persistent photo sessions", () => {
  it("migrates matching legacy data only after a successful native commit", async () => {
    writePhotoSession(session);
    native.invoke.mockResolvedValueOnce({
      session: null, writerToken: "writer", recovered: false, warning: null,
    });
    const opened = await openPersistentPhotoSession("catalog-a");
    expect(opened.session).toEqual(session);
    native.invoke.mockRejectedValueOnce(new Error("disk full"));
    await expect(savePersistentPhotoSession(session, opened.writerToken, 1)).rejects.toThrow("disk full");
    expect(readPhotoSession()).toEqual(session);
    native.invoke.mockResolvedValueOnce(true);
    await expect(savePersistentPhotoSession(session, opened.writerToken, 2)).resolves.toBe(true);
    expect(readPhotoSession()).toBeNull();
  });

  it("prefers native recovery and never imports another catalog's legacy selection", async () => {
    writePhotoSession(session);
    native.invoke.mockResolvedValueOnce({
      session: null, writerToken: "other", recovered: false, warning: null,
    });
    expect((await openPersistentPhotoSession("catalog-b")).session).toBeNull();
    native.invoke.mockResolvedValueOnce({
      session: { ...session, activeAssetId: 300 },
      writerToken: "writer", recovered: true, warning: "已恢复上一份会话。",
    });
    expect(await openPersistentPhotoSession("catalog-a")).toMatchObject({
      session: { activeAssetId: 300 }, recovered: true,
    });
    expect(readPhotoSession()).toEqual(session);
  });
});
