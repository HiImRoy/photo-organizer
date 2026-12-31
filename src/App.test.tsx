import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App from "./App";
import { createAssetQueryV1 } from "./query";
import { SESSION_STORAGE_KEY, writePhotoSession } from "./session";
import * as sessionApi from "./session";
import { emptyEffectiveClassification } from "./types";
import type {
  AssetListItem,
  LibrarySummary,
  ScanProgress,
  SemanticProgress,
  SemanticRuntimeStatus,
  SubjectRuntimeStatus,
} from "./types";

const api = vi.hoisted(() => ({
  chooseLibraryFolder: vi.fn(),
  chooseRelinkFolder: vi.fn(),
  isDesktopRuntime: vi.fn(() => false),
  waitForCatalogReady: vi.fn().mockResolvedValue(undefined),
  fetchLibraries: vi.fn(),
  fetchAssets: vi.fn(),
  fetchMatchingAssetIds: vi.fn(),
  fetchSubjectCounts: vi.fn(),
  applyBatchRating: vi.fn(),
  fetchCaptureMetadataOptions: vi.fn(),
  fetchAssetMembership: vi.fn(),
  fetchAssetPosition: vi.fn(),
  fetchAssetNeighbor: vi.fn(),
  fetchAssetGroups: vi.fn(),
  fetchAssetsInGroup: vi.fn(),
  chooseOrganizationTargetFolder: vi.fn(),
  grantOrganizationTargetParent: vi.fn(),
  createOrganizationPlanV2: vi.fn(),
  readOrganizationPlanV2: vi.fn(),
  listRecentOrganizationPlansV2: vi.fn(),
  fetchAssetDetail: vi.fn(),
  fetchFavoriteAssetIds: vi.fn(),
  fetchFavoriteAssets: vi.fn(),
  fetchCollections: vi.fn(),
  fetchBrowseNodes: vi.fn(),
  createCollection: vi.fn(),
  fetchCollection: vi.fn(),
  addAssetsToCollection: vi.fn(),
  addAssetsToCollections: vi.fn(),
  renameCollection: vi.fn(),
  moveCollection: vi.fn(),
  deleteCollection: vi.fn(),
  removeAssetsFromCollection: vi.fn(),
  moveAssetsBetweenCollections: vi.fn(),
  searchLocalImages: vi.fn(),
  fetchDuplicateGroups: vi.fn(),
  fetchSimilarAssets: vi.fn(),
  fetchSimilarAssetSearch: vi.fn(),
  renderEditPreview: vi.fn(),
  fetchClassificationRegistry: vi.fn(),
  startLibraryScan: vi.fn(),
  rescanLibrary: vi.fn(),
  cancelLibraryScan: vi.fn(),
  fetchThumbnail: vi.fn(),
  fetchPreview: vi.fn(),
  removeLibrary: vi.fn(),
  relinkLibrary: vi.fn(),
  setLibraryParent: vi.fn(),
  assignAssetToLibrary: vi.fn(),
  openLibraryInExplorer: vi.fn(),
  fetchGpuCapabilities: vi.fn(),
  fetchSemanticStatus: vi.fn(),
  fetchSubjectStatus: vi.fn(),
  prepareSemanticModel: vi.fn(),
  prepareSubjectModel: vi.fn(),
  fetchSemanticCatalog: vi.fn(),
  fetchLibraryFolders: vi.fn(),
  fetchSemanticGroups: vi.fn(),
  fetchSemanticProgress: vi.fn(),
  startSemanticAnalysis: vi.fn(),
  startSemanticAnalysisForAssets: vi.fn(),
  reanalyzeAsset: vi.fn(),
  updateClassificationOverride: vi.fn(),
  updateAssetRating: vi.fn(),
  updateAssetColorLabel: vi.fn(),
  setAssetFavorite: vi.fn(),
  updateTagOverride: vi.fn(),
  restoreAutoClassification: vi.fn(),
  pauseSemanticAnalysis: vi.fn(),
  resumeSemanticAnalysis: vi.fn(),
  cancelSemanticAnalysis: vi.fn(),
  subscribeScanProgress: vi.fn(),
  subscribeSemanticProgress: vi.fn(),
  subscribeSemanticStatus: vi.fn(),
  subscribeSubjectStatus: vi.fn(),
}));

vi.mock("./api", () => api);

const library: LibrarySummary = {
  id: 7,
  rootPath: "C:\\fixtures\\中文 图库",
  name: "中文 图库",
  sourcePath: "C:\\fixtures\\中文 图库",
  sourceIdentityKey: "c:/fixtures/中文 图库",
  parentLibraryId: null,
  displayOrder: 0,
  createdAt: "2026-08-06T10:00:00Z",
  lastScanAt: "2026-08-06T10:10:00Z",
  status: "ready",
  assetCount: 1,
  presentCount: 1,
  missingCount: 0,
  semanticPendingCount: 0,
};

const asset: AssetListItem = {
  id: 12,
  libraryId: 7,
  absolutePath: "C:\\fixtures\\中文 图库\\晚霞.png",
  relativePath: "晚霞.png",
  fileName: "晚霞.png",
  extension: "png",
  fileSize: 2048,
  modifiedAt: Date.parse("2026-08-06T09:00:00Z"),
  width: 1200,
  height: 800,
  orientation: 1,
  captureTime: "2026-08-05T18:30:00",
  cameraMake: "FUJIFILM",
  cameraModel: "X-T5",
  lensModel: "XF16-55mmF2.8",
  exposureTime: "1/250",
  aperture: 5.6,
  iso: 200,
  focalLength: 35,
  fileStatus: "present",
  scanStatus: "indexed",
  analysisStatus: "completed",
  errorMessage: null,
  thumbnailAvailable: true,
  brightness: 0.64,
  contrast: 0.5,
  toneLabel: "balanced",
  saturation: 0.72,
  chroma: 0.68,
  saturationLabel: "high",
  dominantColor: "#D76A52",
  dominantColorCategory: "orange",
  colorPalette: {
    algorithmVersion: "accent-oklab-v3",
    coveragePalette: [
      {
        rank: 1,
        color: "#D76A52",
        category: "orange",
        areaCoverage: 0.62,
        saliencyCoverage: 0.58,
        localContrast: 0.3,
        chroma: 0.14,
        spatialCoherence: 0.8,
      },
    ],
    prominentPalette: [
      {
        rank: 1,
        color: "#D76A52",
        category: "orange",
        areaCoverage: 0.62,
        saliencyCoverage: 0.58,
        localContrast: 0.3,
        chroma: 0.14,
        spatialCoherence: 0.8,
      },
      {
        rank: 2,
        color: "#294B70",
        category: "blue",
        areaCoverage: 0.2,
        saliencyCoverage: 0.24,
        localContrast: 0.42,
        chroma: 0.12,
        spatialCoherence: 0.56,
      },
    ],
  },
  neutralRatio: 0.12,
  dominantColorCoverage: 0.72,
  semanticStatus: "completed",
  semanticError: null,
  semanticAnalyzedAt: "2026-08-06T10:00:00Z",
  rating: 0,
  colorLabel: null,
  semanticLabels: [
    {
      labelId: "sunset",
      displayName: "日落",
      categoryGroup: "context",
      similarity: 0.31,
      threshold: 0.16,
      modelName: "SigLIP2-Base-Patch16-224",
      modelVersion: "test",
      analysisVersion: "test",
      taxonomyVersion: "photo-organizer-taxonomy-v2",
      analyzedAt: "2026-08-06T10:00:00Z",
      isManual: false,
      isPrimary: true,
    },
  ],
  classification: emptyEffectiveClassification(),
};

const secondAsset: AssetListItem = {
  ...asset,
  id: 13,
  absolutePath: "C:\\fixtures\\中文 图库\\海边.png",
  relativePath: "海边.png",
  fileName: "海边.png",
  dominantColor: "#3D78A2",
  dominantColorCategory: "blue",
};

const thirdAsset: AssetListItem = {
  ...asset,
  id: 14,
  absolutePath: "C:\\fixtures\\中文 图库\\山谷.png",
  relativePath: "山谷.png",
  fileName: "山谷.png",
  dominantColor: "#6E8A63",
  dominantColorCategory: "green",
};

function sidebarButtonWithTitle(title: string): HTMLButtonElement | undefined {
  return Array.from(document.querySelectorAll<HTMLButtonElement>("button.nav-row[title]")).find(
    (button) => button.title === title,
  );
}

let progressListener: ((progress: ScanProgress) => void) | undefined;
let semanticProgressListener: ((progress: SemanticProgress) => void) | undefined;
let semanticStatusListener: ((status: SemanticRuntimeStatus) => void) | undefined;
let subjectStatusListener: ((status: SubjectRuntimeStatus) => void) | undefined;

function semanticRuntimeStatus(
  status: string,
  selectedBackend: string | null,
  message = status,
): SemanticRuntimeStatus {
  return {
    status,
    message,
    model: {
      name: "SigLIP2-SO400M-Patch14-384",
      version: "test",
      analysisVersion: "test",
      license: "Apache-2.0",
      installed: true,
      modelSizeBytes: 1,
      modelSha256: "test",
      supportedBackends: ["cpu", "direct_ml"],
    },
    selectedBackend,
  };
}

beforeEach(() => {
  vi.clearAllMocks();
  api.isDesktopRuntime.mockReturnValue(false);
  api.waitForCatalogReady.mockResolvedValue(undefined);
  window.localStorage.removeItem("photo-organizer-theme");
  window.localStorage.removeItem("photo-organizer-settings");
  window.localStorage.removeItem(SESSION_STORAGE_KEY);
  window.localStorage.removeItem("photo-organizer-saved-filters-v1");
  progressListener = undefined;
  semanticProgressListener = undefined;
  semanticStatusListener = undefined;
  subjectStatusListener = undefined;
  api.chooseLibraryFolder.mockResolvedValue(null);
  api.chooseRelinkFolder.mockResolvedValue(null);
  api.relinkLibrary.mockReset();
  api.fetchLibraries.mockResolvedValue([]);
  api.fetchAssets.mockResolvedValue({ items: [], total: 0, page: 1, pageSize: 200 });
  api.fetchMatchingAssetIds.mockResolvedValue(Array.from({ length: 10000 }, (_, index) => index + 1));
  api.fetchSubjectCounts.mockResolvedValue([]);
  api.applyBatchRating.mockResolvedValue(undefined);
  api.fetchCaptureMetadataOptions.mockResolvedValue([]);
  api.fetchAssetMembership.mockResolvedValue(null);
  api.fetchAssetPosition.mockResolvedValue(null);
  api.fetchAssetNeighbor.mockResolvedValue(null);
  api.fetchAssetGroups.mockResolvedValue({
    groups: [],
    groupCount: 0,
    globalUniqueTotal: 0,
    page: 1,
    pageSize: 100,
  });
  api.fetchAssetsInGroup.mockResolvedValue({ items: [], total: 0, page: 1, pageSize: 120 });
  api.chooseOrganizationTargetFolder.mockResolvedValue(null);
  api.grantOrganizationTargetParent.mockResolvedValue(null);
  api.createOrganizationPlanV2.mockResolvedValue(null);
  api.readOrganizationPlanV2.mockResolvedValue(null);
  api.listRecentOrganizationPlansV2.mockResolvedValue([]);
  api.fetchAssetDetail.mockResolvedValue(null);
  api.fetchFavoriteAssetIds.mockResolvedValue([]);
  api.fetchFavoriteAssets.mockResolvedValue([]);
  api.fetchCollections.mockResolvedValue([]);
  api.fetchBrowseNodes.mockResolvedValue([]);
  api.createCollection.mockResolvedValue(null);
  api.fetchCollection.mockResolvedValue(null);
  api.addAssetsToCollection.mockResolvedValue(null);
  api.addAssetsToCollections.mockResolvedValue([]);
  api.renameCollection.mockResolvedValue(null);
  api.moveCollection.mockResolvedValue(null);
  api.deleteCollection.mockResolvedValue(null);
  api.removeAssetsFromCollection.mockResolvedValue(null);
  api.moveAssetsBetweenCollections.mockResolvedValue({
    affectedAssetCount: 0,
    skippedAssetCount: 0,
  });
  api.searchLocalImages.mockResolvedValue({
    query: "",
    normalizedQuery: "",
    embeddedAssetCount: 0,
    items: [],
  });
  api.fetchDuplicateGroups.mockResolvedValue([]);
  api.fetchSimilarAssets.mockResolvedValue([]);
  api.fetchSimilarAssetSearch.mockResolvedValue({
    dimension: "color",
    items: [],
    candidateCount: 0,
    omittedCount: 0,
    truncated: false,
  });
  api.renderEditPreview.mockResolvedValue("data:image/jpeg;base64,ZmFrZQ==");
  api.updateAssetRating.mockResolvedValue(null);
  api.updateAssetColorLabel.mockResolvedValue(null);
  api.setAssetFavorite.mockResolvedValue(true);
  api.fetchClassificationRegistry.mockResolvedValue([]);
  api.startLibraryScan.mockResolvedValue({ taskId: "task-1" });
  api.rescanLibrary.mockResolvedValue({ taskId: "task-2" });
  api.cancelLibraryScan.mockResolvedValue({ taskId: "task-1", accepted: true });
  api.fetchThumbnail.mockResolvedValue("data:image/jpeg;base64,ZmFrZQ==");
  api.fetchPreview.mockResolvedValue("data:image/jpeg;base64,ZmFrZQ==");
  api.removeLibrary.mockResolvedValue(true);
  api.setLibraryParent.mockResolvedValue(true);
  api.assignAssetToLibrary.mockResolvedValue(true);
  api.openLibraryInExplorer.mockResolvedValue(undefined);
  api.fetchGpuCapabilities.mockResolvedValue({
    status: "integrated_only",
    message: "仅检测到集成或共享显存适配器；按当前策略不启用独立 GPU 加速。",
    adapters: [],
    selectedAdapterIndex: null,
    dedicatedGpuAvailable: false,
    recommendedAnalysisBatchSize: 8,
    highCapacityBatchCeiling: 0,
    adapterMemory: null,
    directml: {
      id: "directml",
      state: "not_configured",
      message: "DirectML Provider 尚未接入，当前分析使用 CPU。",
    },
  });
  api.fetchSemanticStatus.mockResolvedValue({
    status: "model_unavailable",
    message: "not installed",
    model: {
      name: "none",
      version: "0",
      analysisVersion: "semantic-interface-v1",
      license: null,
      installed: false,
      modelSizeBytes: null,
      modelSha256: null,
      supportedBackends: ["cpu"],
    },
    selectedBackend: null,
  });
  api.prepareSemanticModel.mockResolvedValue({
    status: "ready",
    message: "ready",
    model: {
      name: "SigLIP2-SO400M-Patch14-384",
      version: "test",
      analysisVersion: "test",
      license: "Apache-2.0",
      installed: true,
      modelSizeBytes: 378_000_135,
      modelSha256: "test",
      supportedBackends: ["cpu"],
    },
    selectedBackend: "cpu",
  });
  api.fetchSubjectStatus.mockResolvedValue({
    status: "ready",
    message: "ready",
    model: {
      name: "PicoDet-S-COCO",
      version: "test",
      analysisVersion: "test",
      license: "Apache-2.0",
      installed: true,
      modelSizeBytes: 1,
      modelSha256: "test",
      supportedBackends: ["cpu"],
    },
    faceModel: {
      name: "YuNet-FaceDetector",
      version: "test",
      analysisVersion: "test",
      license: "MIT",
      installed: true,
      modelSizeBytes: 1,
      modelSha256: "test",
      supportedBackends: ["cpu"],
    },
    selectedBackend: "cpu",
  });
  api.subscribeSemanticStatus.mockImplementation(
    async (listener: (status: SemanticRuntimeStatus) => void) => {
      semanticStatusListener = listener;
      return vi.fn();
    },
  );
  api.subscribeSubjectStatus.mockImplementation(
    async (listener: (status: SubjectRuntimeStatus) => void) => {
      subjectStatusListener = listener;
      return vi.fn();
    },
  );
  api.prepareSubjectModel.mockResolvedValue({
    status: "ready",
    message: "ready",
    model: {
      name: "PicoDet-S-COCO",
      version: "test",
      analysisVersion: "test",
      license: "Apache-2.0",
      installed: true,
      modelSizeBytes: 1,
      modelSha256: "test",
      supportedBackends: ["cpu"],
    },
    faceModel: {
      name: "YuNet-FaceDetector",
      version: "test",
      analysisVersion: "test",
      license: "MIT",
      installed: true,
      modelSizeBytes: 1,
      modelSha256: "test",
      supportedBackends: ["cpu"],
    },
    selectedBackend: "cpu",
  });
  api.fetchSemanticCatalog.mockResolvedValue([]);
  api.fetchLibraryFolders.mockResolvedValue([]);
  api.fetchSemanticGroups.mockResolvedValue([]);
  api.fetchSemanticProgress.mockResolvedValue(null);
  api.startSemanticAnalysis.mockResolvedValue({ jobId: "semantic-1" });
  api.reanalyzeAsset.mockResolvedValue({ jobId: "semantic-2" });
  api.pauseSemanticAnalysis.mockResolvedValue({ jobId: "semantic-1", accepted: true });
  api.resumeSemanticAnalysis.mockResolvedValue({ jobId: "semantic-1", accepted: true });
  api.cancelSemanticAnalysis.mockResolvedValue({ jobId: "semantic-1", accepted: true });
  api.subscribeScanProgress.mockImplementation(
    async (listener: (progress: ScanProgress) => void) => {
      progressListener = listener;
      return vi.fn();
    },
  );
  api.subscribeSemanticProgress.mockImplementation(
    async (listener: (progress: SemanticProgress) => void) => {
      semanticProgressListener = listener;
      return vi.fn();
    },
  );
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
});

it("suppresses the browser context menu outside editable controls", () => {
  render(<App />);

  const appRoot = document.querySelector<HTMLElement>(".photo-app");
  expect(appRoot).not.toBeNull();

  const canvasMenuEvent = new MouseEvent("contextmenu", {
    bubbles: true,
    cancelable: true,
  });
  appRoot?.dispatchEvent(canvasMenuEvent);
  expect(canvasMenuEvent.defaultPrevented).toBe(true);

  const searchInput = screen.getByRole("textbox", { name: "搜索图片" });
  const inputMenuEvent = new MouseEvent("contextmenu", {
    bubbles: true,
    cancelable: true,
  });
  searchInput.dispatchEvent(inputMenuEvent);
  expect(inputMenuEvent.defaultPrevented).toBe(false);
});

describe("PhotoOrganizer application shell", () => {
  it("waits for the desktop catalog before database reads while keeping settings usable", async () => {
    let releaseReadiness: (() => void) | undefined;
    api.isDesktopRuntime.mockReturnValue(true);
    api.waitForCatalogReady.mockImplementation(
      () => new Promise<void>((resolve) => (releaseReadiness = resolve)),
    );
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });

    render(<App />);

    expect(await screen.findByText("正在准备本地图库")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "打开设置" })).toBeInTheDocument();
    expect(api.waitForCatalogReady).toHaveBeenCalledTimes(1);
    expect(api.fetchLibraries).not.toHaveBeenCalled();
    expect(api.fetchAssets).not.toHaveBeenCalled();

    await act(async () => {
      releaseReadiness?.();
      await Promise.resolve();
    });

    expect(await screen.findByRole("button", { name: asset.fileName })).toBeInTheDocument();
    expect(api.fetchLibraries).toHaveBeenCalledTimes(1);
  });

  it("toggles themes from the rail and keeps the Settings preference in sync", async () => {
    const user = userEvent.setup();
    render(<App />);

    const app = document.querySelector<HTMLElement>(".photo-app");
    const navigation = await screen.findByRole("navigation", { name: "工作区导航" });
    const getThemeToggle = () =>
      within(navigation).getByRole("button", { name: /切换到(?:白天|深色)模式/ });
    expect(app).not.toHaveClass("theme-light");
    expect(getThemeToggle()).toHaveAccessibleName("切换到白天模式");
    expect(getThemeToggle().querySelector("svg circle")).toBeInTheDocument();

    await user.click(getThemeToggle());
    expect(app).toHaveClass("theme-light");
    expect(window.localStorage.getItem("photo-organizer-theme")).toBe("light");
    expect(getThemeToggle()).toHaveAccessibleName("切换到深色模式");
    expect(getThemeToggle().querySelector("svg circle")).not.toBeInTheDocument();
    expect(within(navigation).getByRole("button", { name: "打开设置" })).toBeInTheDocument();

    await user.click(within(navigation).getByRole("button", { name: "打开设置" }));
    const settings = screen.getByRole("dialog", { name: "设置" });
    expect(within(settings).getByRole("radio", { name: "白天" })).toBeChecked();

    await user.click(within(settings).getByRole("radio", { name: "深色" }));
    expect(app).not.toHaveClass("theme-light");
    expect(window.localStorage.getItem("photo-organizer-theme")).toBe("dark");
    expect(getThemeToggle()).toHaveAccessibleName("切换到白天模式");
  });

  it("keeps import and theme controls out of the top action group", async () => {
    api.fetchLibraries.mockResolvedValue([library]);
    render(<App />);

    const actionGroup = await screen.findByRole("group", { name: "图库操作" });
    expect(within(actionGroup).queryByRole("button", { name: "导入" })).not.toBeInTheDocument();
    expect(
      within(actionGroup).queryByRole("button", { name: /白天|深色/ }),
    ).not.toBeInTheDocument();
    expect(within(actionGroup).queryByRole("button", { name: "打开设置" })).not.toBeInTheDocument();
    const navigation = screen.getByRole("navigation", { name: "工作区导航" });
    expect(within(navigation).getByRole("button", { name: /切换到白天模式/ })).toBeInTheDocument();
    expect(within(navigation).getByRole("button", { name: "打开设置" })).toBeInTheDocument();
    expect(within(actionGroup).getAllByRole("button").at(-1)).toHaveTextContent("分析");
  });

  it("shows the first-run empty state and import action", async () => {
    render(<App />);
    expect(await screen.findByRole("heading", { name: "建立本地图片库" })).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: "选择照片文件夹" }).length).toBeGreaterThan(0);
  });

  it("relinks an unavailable library only after confirming both paths", async () => {
    const user = userEvent.setup();
    const unavailable = { ...library, status: "unavailable" };
    const newPath = "D:\\照片 归档\\图库";
    const updated = { ...library, sourcePath: newPath, rootPath: newPath };
    api.fetchLibraries.mockResolvedValue([unavailable]);
    api.chooseRelinkFolder.mockResolvedValue(newPath);
    api.relinkLibrary.mockResolvedValue(updated);
    render(<App />);

    const row = await screen.findByRole("button", { name: /位置不可用/ });
    fireEvent.contextMenu(row);
    await user.click(
      within(screen.getByRole("menu")).getByRole("button", { name: "更改图库地址…" }),
    );
    let dialog = await screen.findByRole("dialog", { name: "更改图库地址" });
    expect(within(dialog).getByText(library.sourcePath)).toBeInTheDocument();
    expect(within(dialog).getByText(newPath)).toBeInTheDocument();
    expect(api.relinkLibrary).not.toHaveBeenCalled();
    await user.click(within(dialog).getByRole("button", { name: "取消" }));
    expect(api.relinkLibrary).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: /图库菜单$/ }));
    await user.click(
      within(screen.getByRole("menu")).getByRole("button", { name: "更改图库地址…" }),
    );
    dialog = await screen.findByRole("dialog", { name: "更改图库地址" });
    api.fetchLibraries.mockResolvedValue([updated]);
    await user.click(within(dialog).getByRole("button", { name: "确认更改" }));
    await waitFor(() =>
      expect(api.relinkLibrary).toHaveBeenCalledWith(
        library.id,
        newPath,
        library.sourcePath,
        expect.any(Function),
      ),
    );
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: "更改图库地址" })).not.toBeInTheDocument(),
    );
    expect(api.startLibraryScan).not.toHaveBeenCalled();
    expect(api.rescanLibrary).not.toHaveBeenCalled();
    expect(screen.getByText(library.name, { selector: ".nav-row span" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /位置不可用/ })).not.toBeInTheDocument();
  });

  it("keeps the relink dialog open for errors and prevents duplicate submissions", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.chooseRelinkFolder.mockResolvedValue("D:\\照片");
    let rejectRelink!: (reason: Error) => void;
    api.relinkLibrary.mockReturnValue(
      new Promise((_, reject) => {
        rejectRelink = reject;
      }),
    );
    render(<App />);
    await user.click(await screen.findByRole("button", { name: /图库菜单$/ }));
    await user.click(
      within(screen.getByRole("menu")).getByRole("button", { name: "更改图库地址…" }),
    );
    const dialog = await screen.findByRole("dialog", { name: "更改图库地址" });
    await user.click(within(dialog).getByRole("button", { name: "确认更改" }));
    expect(within(dialog).getByRole("status")).toHaveTextContent("正在校验");
    act(() => api.relinkLibrary.mock.calls[0][3]({ verified: 100, total: 30000 }));
    expect(within(dialog).getByRole("status")).toHaveTextContent("100 / 30000");
    expect(within(dialog).getByRole("button", { name: "取消" })).toBeDisabled();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(dialog).toBeInTheDocument();
    await act(async () => rejectRelink(new Error("文件不匹配")));
    expect(within(dialog).getByRole("alert")).toHaveTextContent("文件不匹配");
    expect(api.relinkLibrary).toHaveBeenCalledOnce();
    await user.click(within(dialog).getByRole("button", { name: "取消" }));
  });

  it("confirms library reanalysis and preserves the existing library without importing", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    render(<App />);

    await user.click(await screen.findByRole("button", { name: /图库菜单$/ }));
    let menu = screen.getByRole("menu");
    await user.click(within(menu).getByRole("button", { name: "重新分析图库…" }));

    let dialog = await screen.findByRole("dialog", { name: "重新分析图库" });
    expect(dialog).toHaveClass("collection-action-dialog", "reanalyze-library-dialog");
    expect(dialog.querySelectorAll(".reanalyze-library-dialog-copy")).toHaveLength(2);
    expect(
      within(dialog).getByText(/已有自动分析结果只会在新结果成功写入后逐张替换/),
    ).toBeInTheDocument();
    expect(within(dialog).getByText(/失败或取消时保留先前有效结果/)).toBeInTheDocument();
    expect(within(dialog).getByText(/手动标签、星级、颜色标记、收藏/)).toBeInTheDocument();
    expect(within(dialog).getByText(/不会重新导入图片，也不会修改原图/)).toBeInTheDocument();
    expect(api.startSemanticAnalysis).not.toHaveBeenCalled();

    await user.click(within(dialog).getByRole("button", { name: "取消" }));
    expect(api.startSemanticAnalysis).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: /图库菜单$/ }));
    menu = screen.getByRole("menu");
    await user.click(within(menu).getByRole("button", { name: "重新分析图库…" }));
    dialog = screen.getByRole("dialog", { name: "重新分析图库" });
    const cancelButton = within(dialog).getByRole("button", { name: "取消" });
    await waitFor(() => expect(cancelButton).toHaveFocus());
    fireEvent.keyDown(dialog, { key: "Escape" });
    expect(screen.queryByRole("dialog", { name: "重新分析图库" })).not.toBeInTheDocument();
    expect(api.startSemanticAnalysis).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: /图库菜单$/ }));
    menu = screen.getByRole("menu");
    await user.click(within(menu).getByRole("button", { name: "重新分析图库…" }));
    dialog = screen.getByRole("dialog", { name: "重新分析图库" });
    await user.click(within(dialog).getByRole("button", { name: "重新分析" }));

    await waitFor(() =>
      expect(api.startSemanticAnalysis).toHaveBeenCalledWith(
        library.id,
        true,
        expect.objectContaining({ batchSize: expect.any(Number) }),
      ),
    );
    expect(api.rescanLibrary).not.toHaveBeenCalled();
    expect(api.startLibraryScan).not.toHaveBeenCalled();
  });

  it("keeps the library menu inside the viewport and restores trigger focus on Escape", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    render(<App />);

    const trigger = await screen.findByRole("button", { name: "中文 图库图库菜单" });
    const libraryArea = trigger.closest<HTMLElement>(".sidebar-library-area");
    expect(libraryArea).not.toBeNull();
    const makeRect = (left: number, top: number, width: number, height: number) =>
      ({
        x: left,
        y: top,
        left,
        top,
        right: left + width,
        bottom: top + height,
        width,
        height,
        toJSON: () => ({}),
      }) as DOMRect;
    let triggerRect = makeRect(220, 650, 21, 23);
    let libraryAreaRect = makeRect(0, 100, 270, 590);
    vi.spyOn(trigger, "getBoundingClientRect").mockImplementation(() => triggerRect);
    vi.spyOn(libraryArea as HTMLElement, "getBoundingClientRect").mockImplementation(
      () => libraryAreaRect,
    );

    await user.click(trigger);
    let menu = await screen.findByRole("menu");
    expect(menu.parentElement).toBe(document.querySelector(".photo-app"));
    expect(libraryArea).not.toContainElement(menu);
    expect(menu.style.top).toBe("396px");
    expect(
      Number.parseFloat(menu.style.top) + menu.querySelectorAll("button").length * 34 + 12,
    ).toBeLessThan(window.innerHeight - 8);

    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(trigger).toHaveFocus();

    triggerRect = makeRect(220, 20, 21, 23);
    libraryAreaRect = makeRect(0, 0, 270, 400);
    await user.keyboard("{Enter}");
    menu = await screen.findByRole("menu");
    await waitFor(() => expect(menu).toHaveStyle({ top: "47px" }));
    expect(within(menu).getByRole("button", { name: "重新扫描" })).toHaveFocus();
    expect(menu.querySelectorAll("button")).toHaveLength(7);
  });

  it("disables reanalysis for a source library with an overlapping active analysis job", async () => {
    const user = userEvent.setup();
    const childLibrary = {
      ...library,
      id: 8,
      name: "子图库",
      rootPath: "C:\\fixtures\\中文 图库\\子图库",
      sourcePath: "C:\\fixtures\\中文 图库\\子图库",
      sourceIdentityKey: "c:/fixtures/中文 图库/子图库",
      parentLibraryId: library.id,
    };
    api.fetchLibraries.mockResolvedValue([library, childLibrary]);
    render(<App />);
    await waitFor(() => expect(semanticProgressListener).toBeDefined());

    act(() => {
      semanticProgressListener?.({
        jobId: "semantic-active",
        libraryId: library.id,
        status: "running",
        total: 2,
        processed: 1,
        completed: 1,
        failed: 0,
        skipped: 0,
        currentAssetId: null,
        currentPath: null,
        executionBackend: "cpu",
        modelName: "SigLIP2",
        modelVersion: "test",
        error: null,
      });
    });

    await user.click(await screen.findByRole("button", { name: /子图库图库菜单$/ }));
    expect(
      within(screen.getByRole("menu")).getByRole("button", { name: "重新分析图库…" }),
    ).toBeDisabled();
  });

  it("hides library reanalysis when no source path is registered", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([{ ...library, sourcePath: "" }]);
    render(<App />);

    await user.click(await screen.findByRole("button", { name: /图库菜单$/ }));
    expect(
      within(screen.getByRole("menu")).queryByRole("button", { name: "重新分析图库…" }),
    ).not.toBeInTheDocument();
  });

  it("keeps people subject filters available before the semantic catalog loads", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchSemanticCatalog.mockResolvedValue([]);
    api.fetchSemanticGroups.mockResolvedValue([
      { labelId: "single_person", displayName: "单人", categoryGroup: "subject", assetCount: 3 },
    ]);
    api.fetchSubjectCounts.mockResolvedValue([
      { labelId: "single_person", displayName: "单人", categoryGroup: "subject", assetCount: 3 },
    ]);
    render(<App />);

    const sidebar = screen.getByRole("complementary", { name: "图库与筛选" });
    const subjectPanel = (await within(sidebar).findByText("主体")).closest(".panel-section");
    const countBadge = subjectPanel?.querySelector(".panel-section-heading small");
    const singlePersonButton = within(subjectPanel as HTMLElement).getByRole("button", {
      name: /单人/,
    });

    expect(countBadge).toHaveClass("is-placeholder");
    expect(singlePersonButton).toHaveAttribute("aria-pressed", "false");
    await user.click(singlePersonButton);

    expect(countBadge).not.toHaveClass("is-placeholder");
    expect(countBadge).toHaveTextContent("1");
    expect(singlePersonButton).toHaveAttribute("aria-pressed", "true");
    await waitFor(() => expect(singlePersonButton).toHaveTextContent("3"));
  });

  it("applies capture metadata to the gallery query and exposes a removable filter condition", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 120 });
    api.fetchCaptureMetadataOptions.mockResolvedValue([
      { value: "Canon EOS R5", label: "Canon EOS R5", assetCount: 1 },
    ]);
    render(<App />);

    const sidebar = screen.getByRole("complementary", { name: "图库与筛选" });
    const capturePanel = (await within(sidebar).findByText("拍摄参数")).closest(".panel-section");
    await user.click(within(capturePanel as HTMLElement).getByRole("button", { name: /相机/ }));
    await user.click(await screen.findByRole("button", { name: /Canon EOS R5/ }));

    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({
          filter: expect.objectContaining({
            captureMetadata: expect.objectContaining({ camera: ["Canon EOS R5"] }),
          }),
        }),
      ),
    );
    await user.click(screen.getByRole("button", { name: "筛选 1" }));
    const filterDialog = screen.getByRole("dialog", { name: "当前条件" });
    expect(filterDialog).toHaveTextContent("相机");
    expect(filterDialog).toHaveTextContent("Canon EOS R5");

    await user.click(
      within(filterDialog).getByRole("button", {
        name: "移除筛选条件：相机 Canon EOS R5",
      }),
    );
    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({
          filter: expect.objectContaining({
            captureMetadata: expect.objectContaining({ camera: [] }),
          }),
        }),
      ),
    );
  });

  it("filters all model-native subjects in one ordered two-column group", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchSemanticGroups.mockResolvedValue([
      { labelId: "car", displayName: "汽车", categoryGroup: "subject", assetCount: 4 },
      { labelId: "plant", displayName: "植物", categoryGroup: "subject", assetCount: 8 },
    ]);
    api.fetchSubjectCounts.mockResolvedValue([
      { labelId: "car", displayName: "汽车", categoryGroup: "subject", assetCount: 4 },
      { labelId: "plant", displayName: "植物", categoryGroup: "subject", assetCount: 8 },
    ]);
    const subjectLabels: Array<[string, string, string, boolean]> = [
      ["photo_portrait", "人像", "scene", true],
      ["single_person", "单人", "subject", false],
      ["multiple_people", "多人", "subject", false],
      ["cat", "猫", "subject", false],
      ["dog", "狗", "subject", false],
      ["bicycle", "自行车", "subject", false],
      ["potted_plant", "花盆植物", "subject", false],
      ["animal", "动物", "subject", false],
      ["vehicle", "车辆", "subject", false],
      ["food", "食物", "subject", false],
      ["plant", "植物", "subject", false],
    ];
    api.fetchSemanticCatalog.mockResolvedValue(
      subjectLabels.map(([id, displayName, categoryGroup, isPrimaryCategory]) => ({
        id,
        displayName,
        categoryGroup,
        threshold: 0.2,
        isPrimaryCategory,
        taxonomyVersion: "current",
      })),
    );
    render(<App />);

    const sidebar = screen.getByRole("complementary", { name: "图库与筛选" });
    const subjectHeading = await within(sidebar).findByText("主体");
    const subjectPanel = subjectHeading.closest(".panel-section") as HTMLElement;
    const subjectGroup = within(subjectPanel).getByRole("group", { name: "按主体筛选" });

    expect(within(sidebar).queryByText("拍摄题材")).not.toBeInTheDocument();
    expect(within(subjectPanel).queryByRole("button", { name: "人像" })).not.toBeInTheDocument();
    expect(
      within(subjectGroup)
        .getAllByRole("button")
        .map((button) => button.firstChild?.textContent?.trim()),
    ).toEqual([
      "单人",
      "多人",
      "猫",
      "狗",
      "鸟",
      "其他动物",
      "汽车",
      "自行车",
      "其他交通工具",
      "美食",
      "植物",
      "未知",
    ]);
    expect(subjectPanel.querySelectorAll(".chip-grid")).toHaveLength(1);
    expect(within(subjectPanel).queryByText("更多主体")).not.toBeInTheDocument();
    const subjectButtons = within(subjectGroup).getAllByRole("button");
    expect(subjectButtons.every((button) => button.classList.contains("filter-chip"))).toBe(true);
    expect(subjectButtons.every((button) => button.getAttribute("aria-pressed") === "false")).toBe(
      true,
    );

    const singlePersonButton = within(subjectGroup).getByRole("button", { name: "单人" });
    const multiplePeopleButton = within(subjectGroup).getByRole("button", { name: "多人" });
    await user.click(singlePersonButton);
    await user.click(multiplePeopleButton);

    const matchMode = within(subjectPanel).getByRole("group", { name: "主体标签匹配方式" });
    expect(within(matchMode).getByRole("button", { name: "任一标签" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(singlePersonButton).toHaveAttribute("aria-pressed", "true");
    expect(multiplePeopleButton).toHaveAttribute("aria-pressed", "true");

    await user.click(within(matchMode).getByRole("button", { name: "同时包含" }));
    expect(within(matchMode).getByRole("button", { name: "同时包含" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );

    const carButton = within(subjectGroup).getByRole("button", { name: /^汽车/ });
    await user.click(carButton);
    expect(carButton).toHaveAttribute("aria-pressed", "true");
    await waitFor(() => expect(carButton).toHaveTextContent("4"));

    const plantButton = within(subjectGroup).getByRole("button", { name: /^植物/ });
    await user.click(plantButton);
    expect(plantButton).toHaveAttribute("aria-pressed", "true");
    expect(plantButton).toHaveTextContent("8");
    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({
          filter: expect.objectContaining({
            auxiliaryTags: ["single_person", "multiple_people", "car", "plant"],
          }),
        }),
      ),
    );

    const unknownButton = within(subjectGroup).getByRole("button", { name: "未知" });
    await user.click(unknownButton);
    expect(unknownButton).toHaveAttribute("aria-pressed", "true");
    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({
          filter: expect.objectContaining({
            auxiliaryTags: ["single_person", "multiple_people", "car", "plant", "subject_unknown"],
          }),
        }),
      ),
    );
  });

  it("keeps retired manual values readable without offering them as new choices", async () => {
    const user = userEvent.setup();
    const activeTaxonomy = "photo-organizer-photography-topics-v7";
    const historicalAsset: AssetListItem = {
      ...asset,
      id: 73001,
      semanticLabels: [
        {
          labelId: "photo_macro",
          displayName: "植物",
          categoryGroup: "scene",
          similarity: 0.98,
          threshold: 0.22,
          modelName: "SigLIP2-Base-Patch16-224",
          modelVersion: "v7",
          analysisVersion: "photo-organizer-semantic-topic-candidates-siglip2-v7",
          taxonomyVersion: activeTaxonomy,
          analyzedAt: "2026-10-23T03:12:00Z",
          isManual: false,
          isPrimary: true,
        },
        {
          labelId: "photo_abstract",
          displayName: "抽象艺术",
          categoryGroup: "scene",
          similarity: 0.23,
          threshold: 0.21,
          modelName: "SigLIP2-Base-Patch16-224",
          modelVersion: "v6",
          analysisVersion: "photo-organizer-semantic-topic-candidates-siglip2-v6",
          taxonomyVersion: "photo-organizer-photography-topics-v6",
          analyzedAt: "2026-08-06T10:00:00Z",
          isManual: false,
          isPrimary: true,
        },
      ],
      classification: {
        ...emptyEffectiveClassification(),
        primaryCategory: {
          auto: "photo_other",
          manual: "photo_abstract",
          effective: "photo_other",
          source: "manual",
        },
      },
    };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [historicalAsset],
      total: 1,
      page: 1,
      pageSize: 200,
    });
    api.fetchAssetDetail.mockResolvedValue(historicalAsset);
    api.fetchSemanticCatalog.mockResolvedValue(
      [
        ["photo_portrait", "人像"],
        ["photo_landscape", "风光"],
        ["photo_wildlife", "动物"],
        ["photo_still_life", "静物特写"],
        ["photo_other", "其他（含抽象）"],
      ].map(([id, displayName]) => ({
        id,
        displayName,
        categoryGroup: "scene",
        threshold: 0.2,
        isPrimaryCategory: true,
        taxonomyVersion: activeTaxonomy,
      })),
    );

    render(<App />);
    await user.click(await screen.findByRole("button", { name: historicalAsset.fileName }));
    const details = await screen.findByRole("complementary", { name: "图片详情" });
    await user.click(within(details).getByRole("button", { name: "手动修改" }));

    expect(within(details).getByText("自动：其他（含抽象）")).toBeInTheDocument();
    expect(within(details).getByText("手动：抽象艺术")).toBeInTheDocument();
    expect(within(details).getByText("当前结果：其他（含抽象）")).toBeInTheDocument();
    expect(within(details).getByText("0.230")).toBeInTheDocument();
    expect(within(details).queryByText("0.980")).not.toBeInTheDocument();
    expect(within(details).queryByText("未命中当前题材")).not.toBeInTheDocument();

    const primarySelect = within(details).getAllByRole("combobox")[0];
    expect(
      Array.from((primarySelect as HTMLSelectElement).options).map((option) => option.value),
    ).toEqual([
      "",
      "photo_portrait",
      "photo_landscape",
      "photo_wildlife",
      "photo_still_life",
      "photo_other",
    ]);
  });

  it("shows an automatic other result only after successful analysis", async () => {
    const user = userEvent.setup();
    const automaticOtherAsset: AssetListItem = {
      ...asset,
      id: 73002,
      semanticLabels: [],
      classification: {
        ...emptyEffectiveClassification(),
        primaryCategory: {
          auto: "photo_other",
          manual: null,
          effective: "photo_other",
          source: "auto",
        },
      },
    };
    const failedAsset: AssetListItem = {
      ...automaticOtherAsset,
      id: 73003,
      absolutePath: "C:\\fixtures\\中文 图库\\识别失败.png",
      relativePath: "识别失败.png",
      fileName: "识别失败.png",
      semanticStatus: "failed",
      semanticError: "识别超时",
    };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [automaticOtherAsset, failedAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    api.fetchAssetDetail.mockImplementation((assetId: number) =>
      Promise.resolve(assetId === automaticOtherAsset.id ? automaticOtherAsset : failedAsset),
    );

    render(<App />);
    await user.click(await screen.findByRole("button", { name: automaticOtherAsset.fileName }));
    const details = await screen.findByRole("complementary", { name: "图片详情" });
    expect(within(details).getByText(/分析已完成，没有命中四个当前题材/)).toBeInTheDocument();
    expect(within(details).queryByText("0.000")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: failedAsset.fileName }));
    await waitFor(() => expect(within(details).getByText("识别超时")).toBeInTheDocument());
    expect(within(details).queryByText(/分析已完成，没有命中四个当前题材/)).not.toBeInTheDocument();
  });

  it("groups the current results through the browse grouping selector", async () => {
    const user = userEvent.setup();
    const portraitAsset = {
      ...asset,
      id: 1201,
      classification: {
        ...asset.classification,
        primaryCategory: {
          auto: "photo_portrait",
          manual: null,
          effective: "photo_portrait",
          source: "auto" as const,
        },
      },
    };
    const landscapeAsset = {
      ...secondAsset,
      id: 1301,
      classification: {
        ...secondAsset.classification,
        primaryCategory: {
          auto: "photo_landscape",
          manual: null,
          effective: "photo_landscape",
          source: "auto" as const,
        },
      },
    };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [portraitAsset, landscapeAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    api.fetchAssetGroups.mockResolvedValue({
      groups: [
        { key: "photo_portrait", uniqueCount: 1 },
        { key: "photo_landscape", uniqueCount: 1 },
      ],
      groupCount: 2,
      globalUniqueTotal: 2,
      page: 1,
      pageSize: 100,
    });
    api.fetchAssetsInGroup.mockImplementation((_query, _groupBy, groupKey) =>
      Promise.resolve({
        items: groupKey === "photo_portrait" ? [portraitAsset] : [landscapeAsset],
        total: 1,
        page: 1,
        pageSize: 120,
      }),
    );
    render(<App />);

    await screen.findByRole("button", { name: "晚霞.png" });
    const groupSelect = screen.getByRole("combobox", { name: "分组" });
    const fetchCount = api.fetchAssets.mock.calls.length;
    await user.selectOptions(groupSelect, "primary_category");

    expect(
      await screen.findByText("人像", { selector: ".group-heading strong" }),
    ).toBeInTheDocument();
    expect(screen.getByText("风光", { selector: ".group-heading strong" })).toBeInTheDocument();
    const portraitGroupToggle = screen.getByRole("button", { name: /展开分组：人像/ });
    expect(portraitGroupToggle).toHaveAttribute("aria-expanded", "false");
    expect(api.fetchAssetsInGroup).not.toHaveBeenCalled();
    await user.click(portraitGroupToggle);
    const portraitGroup = portraitGroupToggle.closest("section");
    expect(
      await within(portraitGroup as HTMLElement).findByRole("button", { name: "晚霞.png" }),
    ).toBeInTheDocument();
    expect(portraitGroup?.querySelector(".semantic-group-items")).not.toHaveAttribute("hidden");
    await user.click(portraitGroupToggle);
    expect(portraitGroupToggle).toHaveAttribute("aria-expanded", "false");
    expect(portraitGroup?.querySelector(".semantic-group-items")).toHaveAttribute("hidden");
    expect(api.fetchAssets).toHaveBeenCalledTimes(fetchCount);
    await user.click(portraitGroupToggle);
    expect(portraitGroupToggle).toHaveAttribute("aria-expanded", "true");
    expect(api.fetchAssets.mock.calls.length).toBe(fetchCount);
    expect(api.fetchAssetGroups).toHaveBeenCalledWith(
      expect.objectContaining({ root: { kind: "source", libraryId: 7 } }),
      "primary_category",
      1,
      100,
    );
    expect(api.fetchAssetsInGroup).toHaveBeenCalledWith(
      expect.objectContaining({ root: { kind: "source", libraryId: 7 } }),
      "primary_category",
      "photo_portrait",
      1,
      120,
    );
  });

  it("opens the folder chooser and starts a scan", async () => {
    const user = userEvent.setup();
    api.chooseLibraryFolder.mockResolvedValue("C:\\fixtures\\emoji 😀");
    render(<App />);
    await screen.findByRole("heading", { name: "建立本地图片库" });

    await user.click(screen.getAllByRole("button", { name: "选择照片文件夹" })[0]);

    expect(api.chooseLibraryFolder).toHaveBeenCalledOnce();
    const importDialog = screen.getByRole("dialog", { name: "确认导入方式" });
    expect(importDialog).toBeInTheDocument();
    expect(importDialog.querySelectorAll("small")).toHaveLength(0);
    expect(within(importDialog).queryByText(/关闭后只导入/)).not.toBeInTheDocument();
    expect(within(importDialog).queryByText(/将递归导入/)).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "关闭" })).toHaveClass("dialog-close");
    expect(screen.getByRole("checkbox", { name: "导入子文件夹中的图片" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: "按子文件夹建立图库结构" })).not.toBeChecked();
    await user.click(screen.getByRole("button", { name: "开始导入" }));
    expect(api.startLibraryScan).toHaveBeenCalledWith("C:\\fixtures\\emoji 😀", {
      includeSubfolders: false,
      includeSubfolderImages: true,
      importWorkerCount: 2,
    });
    await user.click(await screen.findByRole("button", { name: "查看后台任务" }));
    expect(await screen.findByText("准备图库")).toBeInTheDocument();
  });

  it("does not reset a scan terminal event received before start resolves", async () => {
    const user = userEvent.setup();
    api.chooseLibraryFolder.mockResolvedValue("C:\\fixtures\\scan");
    let resolveStart: ((value: { taskId: string }) => void) | undefined;
    api.startLibraryScan.mockImplementationOnce(
      () =>
        new Promise<{ taskId: string }>((resolve) => {
          resolveStart = resolve;
        }),
    );
    render(<App />);

    await screen.findByRole("heading", { name: "建立本地图片库" });
    await user.click(screen.getAllByRole("button", { name: "选择照片文件夹" })[0]);
    await user.click(screen.getByRole("button", { name: "开始导入" }));
    await waitFor(() => expect(api.startLibraryScan).toHaveBeenCalledOnce());

    act(() => {
      progressListener?.({
        taskId: "task-1",
        libraryId: 7,
        status: "failed",
        stage: "processing",
        discovered: 2,
        processed: 1,
        succeeded: 0,
        failed: 1,
        skipped: 0,
        missing: 0,
        currentPath: "C:\\fixtures\\scan\\one.png",
        error: "fixture failure",
      });
    });
    await user.click(screen.getByRole("button", { name: "查看后台任务" }));
    expect(await screen.findByText("当前图库 · 导入失败")).toBeInTheDocument();

    expect(resolveStart).toBeDefined();
    await act(async () => {
      resolveStart?.({ taskId: "task-1" });
      await Promise.resolve();
    });
    expect(screen.getByText("当前图库 · 导入失败")).toBeInTheDocument();
    expect(screen.queryByText("当前图库 · 导入中")).not.toBeInTheDocument();

    act(() => {
      progressListener?.({
        taskId: "task-2",
        libraryId: 7,
        status: "failed",
        stage: "processing",
        discovered: 3,
        processed: 2,
        succeeded: 1,
        failed: 1,
        skipped: 0,
        missing: 0,
        currentPath: "C:\\fixtures\\scan\\two.png",
        error: "new fixture failure",
      });
    });
    expect(screen.getByText("当前图库 · 导入失败")).toBeInTheDocument();
    act(() => {
      progressListener?.({
        taskId: "task-1",
        libraryId: 7,
        status: "running",
        stage: "processing",
        discovered: 4,
        processed: 3,
        succeeded: 3,
        failed: 0,
        skipped: 0,
        missing: 0,
        currentPath: "C:\\fixtures\\scan\\late.png",
        error: null,
      });
    });
    expect(screen.getByText("当前图库 · 导入失败")).toBeInTheDocument();
    expect(screen.queryByText("当前图库 · 导入中")).not.toBeInTheDocument();
  });

  it.each([
    ["scan", "cancelled"],
    ["scan", "failed"],
    ["semantic", "cancelled"],
    ["semantic", "failed"],
  ] as const)("refreshes gallery rows and total after %s %s", async (taskKind, status) => {
    api.fetchLibraries.mockResolvedValue([library]);
    let hasTerminalRefresh = false;
    api.fetchAssets.mockImplementation(() =>
      Promise.resolve(
        hasTerminalRefresh
          ? { items: [thirdAsset, secondAsset], total: 2, page: 1, pageSize: 120 }
          : { items: [asset], total: 1, page: 1, pageSize: 120 },
      ),
    );
    render(<App />);

    expect(await screen.findByText("全部匹配 1 张")).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: "晚霞.png" })).toBeInTheDocument();
    hasTerminalRefresh = true;
    act(() => {
      if (taskKind === "scan") {
        progressListener?.({
          taskId: `scan-${status}`,
          libraryId: library.id,
          status,
          stage: "processing",
          discovered: 2,
          processed: status === "cancelled" ? 1 : 2,
          succeeded: status === "cancelled" ? 1 : 0,
          failed: status === "failed" ? 1 : 0,
          skipped: 0,
          missing: 0,
          currentPath: null,
          error: status === "failed" ? "fixture failure" : null,
        });
      } else {
        semanticProgressListener?.({
          jobId: `semantic-${status}`,
          libraryId: library.id,
          status,
          total: 2,
          processed: status === "cancelled" ? 1 : 2,
          completed: status === "cancelled" ? 1 : 0,
          failed: status === "failed" ? 1 : 0,
          skipped: 0,
          currentAssetId: null,
          currentPath: null,
          executionBackend: "cpu",
          modelName: "SigLIP2",
          modelVersion: "test",
          error: status === "failed" ? "fixture failure" : null,
        });
      }
    });

    expect(await screen.findByText("全部匹配 2 张")).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: "山谷.png" })).toBeInTheDocument();
  });

  it("does not reset a semantic terminal event received before start resolves", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchSemanticStatus.mockResolvedValue({
      status: "ready",
      message: "ready",
      model: { name: "SigLIP2-SO400M-Patch14-384", version: "test" },
      selectedBackend: "cpu",
    });
    let resolveStart: ((value: { jobId: string }) => void) | undefined;
    api.startSemanticAnalysis.mockImplementationOnce(
      () =>
        new Promise<{ jobId: string }>((resolve) => {
          resolveStart = resolve;
        }),
    );
    render(<App />);

    const analyzeButton = await screen.findByRole("button", { name: "分析" });
    await user.click(analyzeButton);
    await waitFor(() => expect(api.startSemanticAnalysis).toHaveBeenCalledOnce());

    act(() => {
      semanticProgressListener?.({
        jobId: "semantic-1",
        libraryId: 7,
        status: "completed",
        total: 2,
        processed: 2,
        completed: 2,
        failed: 0,
        skipped: 0,
        currentAssetId: null,
        currentPath: null,
        executionBackend: "cpu",
        modelName: "SigLIP2",
        modelVersion: "test",
        error: null,
      });
    });
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: "查看后台任务" })).not.toBeInTheDocument(),
    );

    expect(resolveStart).toBeDefined();
    await act(async () => {
      resolveStart?.({ jobId: "semantic-1" });
      await Promise.resolve();
    });
    expect(screen.queryByRole("button", { name: "查看后台任务" })).not.toBeInTheDocument();

    act(() => {
      semanticProgressListener?.({
        jobId: "semantic-2",
        libraryId: 7,
        status: "running",
        total: 2,
        processed: 0,
        completed: 0,
        failed: 0,
        skipped: 0,
        currentAssetId: null,
        currentPath: null,
        executionBackend: "cpu",
        modelName: "SigLIP2",
        modelVersion: "test",
        error: null,
      });
    });
    expect(await screen.findByRole("button", { name: "查看后台任务" })).toBeInTheDocument();

    act(() => {
      semanticProgressListener?.({
        jobId: "semantic-2",
        libraryId: 7,
        status: "completed",
        total: 2,
        processed: 2,
        completed: 2,
        failed: 0,
        skipped: 0,
        currentAssetId: null,
        currentPath: null,
        executionBackend: "cpu",
        modelName: "SigLIP2",
        modelVersion: "test",
        error: null,
      });
    });
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: "查看后台任务" })).not.toBeInTheDocument(),
    );
    act(() => {
      semanticProgressListener?.({
        jobId: "semantic-1",
        libraryId: 7,
        status: "running",
        total: 2,
        processed: 1,
        completed: 1,
        failed: 0,
        skipped: 0,
        currentAssetId: 12,
        currentPath: "C:\\fixtures\\late.png",
        executionBackend: "cpu",
        modelName: "SigLIP2",
        modelVersion: "test",
        error: null,
      });
    });
    expect(screen.queryByRole("button", { name: "查看后台任务" })).not.toBeInTheDocument();
  });

  it("can exclude child-folder images while importing a folder", async () => {
    const user = userEvent.setup();
    api.chooseLibraryFolder.mockResolvedValue("C:\\fixtures\\root-only");
    render(<App />);

    await screen.findByRole("heading", { name: "建立本地图片库" });
    await user.click(screen.getAllByRole("button", { name: "选择照片文件夹" })[0]);

    const imageToggle = screen.getByRole("checkbox", { name: "导入子文件夹中的图片" });
    const structureToggle = screen.getByRole("checkbox", { name: "按子文件夹建立图库结构" });
    await user.click(imageToggle);

    expect(imageToggle).not.toBeChecked();
    expect(structureToggle).not.toBeChecked();
    expect(structureToggle).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "开始导入" }));

    expect(api.startLibraryScan).toHaveBeenCalledWith("C:\\fixtures\\root-only", {
      includeSubfolders: false,
      includeSubfolderImages: false,
      importWorkerCount: 2,
    });
  });

  it("persists display, processing, and shortcut settings by function", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(screen.getByRole("button", { name: "打开设置" }));
    const dialog = screen.getByRole("dialog", { name: "设置" });
    expect(dialog).toBeInTheDocument();

    await user.click(within(dialog).getByRole("radio", { name: "单图" }));
    await user.selectOptions(
      within(dialog).getByRole("combobox", { name: "默认每行图片数" }),
      "10",
    );
    await user.click(within(dialog).getByRole("tab", { name: /处理/ }));
    expect(within(dialog).getByText("独立 GPU 加速")).toBeInTheDocument();
    expect(within(dialog).getByText("不可用")).toBeInTheDocument();
    const gpuToggle = within(dialog).getByRole("checkbox", { name: "启用 GPU 加速" });
    expect(gpuToggle).toBeDisabled();
    expect(within(dialog).getByRole("option", { name: "16（自动降为 8）" })).toBeEnabled();
    await user.selectOptions(within(dialog).getByRole("combobox", { name: "导入并行数" }), "1");
    await user.selectOptions(within(dialog).getByRole("combobox", { name: "分析批大小" }), "8");
    await user.click(within(dialog).getByRole("tab", { name: /快捷键/ }));
    const resetButton = within(dialog).getByRole("button", { name: "恢复默认" });
    const doneButton = within(dialog).getByRole("button", { name: "完成" });
    expect(resetButton).toHaveClass("settings-footer-action");
    expect(doneButton).toHaveClass("settings-footer-action");
    expect(resetButton).toHaveClass("settings-footer-action-secondary");
    expect(doneButton).toHaveClass("settings-footer-action-primary");
    expect(within(dialog).getByRole("textbox", { name: "多图预览快捷键" })).toHaveValue("g");
    expect(within(dialog).getByRole("textbox", { name: "单图预览快捷键" })).toHaveValue("f");
    expect(within(dialog).getByText("切换选择").parentElement).toHaveTextContent("空格");
    const ratingShortcut = within(dialog).getByRole("textbox", { name: "3 星快捷键" });
    await user.clear(ratingShortcut);
    await user.type(ratingShortcut, "q");
    await user.click(within(dialog).getByRole("button", { name: "完成" }));

    await waitFor(() => {
      const stored = JSON.parse(window.localStorage.getItem("photo-organizer-settings") ?? "{}");
      expect(stored.startupView).toBe("single");
      expect(stored.defaultGridColumns).toBe(10);
      expect(stored.importWorkerCount).toBe(1);
      expect(stored.analysisBatchSize).toBe(8);
      expect(stored.shortcuts.ratings["3"]).toBe("q");
    });
  });

  it("uses the saved startup view on the next mount", async () => {
    window.localStorage.setItem(
      "photo-organizer-settings",
      JSON.stringify({ startupView: "single", defaultGridColumns: 10 }),
    );
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [{ ...asset, id: 9701 }],
      total: 1,
      page: 1,
      pageSize: 200,
    });

    render(<App />);

    const singleButton = await screen.findByRole("button", { name: "单图预览" });
    expect(singleButton).toHaveClass("is-active");
    await waitFor(() => expect(document.querySelector(".single-workspace")).not.toBeNull());
  });

  it("uses the saved grid density on the next mount", async () => {
    window.localStorage.setItem(
      "photo-organizer-settings",
      JSON.stringify({ startupView: "grid", defaultGridColumns: 10 }),
    );
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [{ ...asset, id: 9702 }],
      total: 1,
      page: 1,
      pageSize: 200,
    });

    render(<App />);

    await waitFor(() => expect(document.querySelector(".grid-workspace-results")).not.toBeNull());
    expect(document.querySelector(".grid-workspace-results")).toHaveStyle(
      "--grid-column-count: 10",
    );
  });

  it("orders the gallery toolbar and keeps its sort, view, filter, and analysis states connected", async () => {
    const user = userEvent.setup();
    render(<App />);

    const toolbar = await screen.findByRole("banner");
    expect(
      Array.from(
        toolbar.querySelectorAll<HTMLElement>(".topbar-actions [data-toolbar-section]"),
      ).map((section) => section.dataset.toolbarSection),
    ).toEqual(["search", "sort", "view", "filter", "analysis"]);

    expect(screen.getByRole("textbox", { name: "搜索图片" })).toBeInTheDocument();
    const sortField = screen.getByRole("combobox", { name: "排序" });
    await user.selectOptions(sortField, "color_saturation");
    expect(sortField).toHaveValue("color_saturation");
    expect(screen.getByRole("combobox", { name: "排序颜色" })).toBeInTheDocument();

    const direction = screen.getByRole("button", { name: "切换排序方向" });
    expect(direction).toHaveAttribute("title", "当前降序");
    await user.click(direction);
    expect(direction).toHaveAttribute("title", "当前升序");

    const gridButton = screen.getByRole("button", { name: "网格视图" });
    const singleButton = screen.getByRole("button", { name: "单图预览" });
    expect(gridButton).toHaveAttribute("aria-pressed", "true");
    await user.click(singleButton);
    expect(singleButton).toHaveAttribute("aria-pressed", "true");
    await user.click(gridButton);
    expect(gridButton).toHaveAttribute("aria-pressed", "true");

    const filterButton = screen.getByRole("button", { name: "筛选" });
    await user.click(filterButton);
    expect(filterButton).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("dialog", { name: "当前条件" })).toBeInTheDocument();

    const analysisControls = screen.getByRole("group", { name: "图库操作" });
    expect(within(analysisControls).getByRole("button", { name: "分析" })).toBeDisabled();
  });

  it("switches between grid and single preview with the view shortcuts", async () => {
    const user = userEvent.setup();
    const viewAsset = { ...asset, id: 712 };
    const viewSecondAsset = { ...secondAsset, id: 713 };
    const screenSource = "data:image/jpeg;base64,c2NyZWVu";
    const originalSource = "data:image/jpeg;base64,b3JpZ2luYWw=";
    api.fetchPreview.mockImplementation((_assetId: number, tier: string) =>
      Promise.resolve(tier === "original" ? originalSource : screenSource),
    );
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [viewAsset, viewSecondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    render(<App />);

    const assetCard = await screen.findByRole("button", { name: viewAsset.fileName });
    const gridButton = screen.getByRole("button", { name: "网格视图" });
    const singleButton = screen.getByRole("button", { name: "单图预览" });
    expect(gridButton).toHaveClass("is-active");
    expect(singleButton).not.toHaveClass("is-active");

    await user.click(assetCard);
    fireEvent.keyDown(assetCard, { key: "3" });
    await waitFor(() => expect(api.updateAssetRating).toHaveBeenCalledWith(viewAsset.id, 3));

    fireEvent.keyDown(assetCard, { key: "f" });
    await waitFor(() => expect(document.querySelector(".single-workspace")).not.toBeNull());
    await waitFor(() => expect(api.fetchPreview).toHaveBeenCalledWith(viewAsset.id, "original"));
    expect(await screen.findByAltText(viewAsset.fileName)).toHaveAttribute("src", originalSource);
    await waitFor(() =>
      expect(api.fetchPreview).toHaveBeenCalledWith(viewSecondAsset.id, "original"),
    );
    expect(singleButton).toHaveClass("is-active");
    expect(gridButton).not.toHaveClass("is-active");

    fireEvent.keyDown(window, { key: "g" });
    await waitFor(() => expect(screen.getByLabelText("图片网格")).toBeInTheDocument());
    expect(gridButton).toHaveClass("is-active");
    expect(singleButton).not.toHaveClass("is-active");
  });

  it("reuses a prefetched adjacent original on filmstrip navigation", async () => {
    const user = userEvent.setup();
    const previewAssets = [asset, secondAsset];
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: previewAssets,
      total: previewAssets.length,
      page: 1,
      pageSize: 200,
    });
    api.fetchPreview.mockImplementation((assetId: number, tier: string) =>
      Promise.resolve(`data:image/jpeg;base64,${tier}-${assetId}`),
    );
    render(<App />);

    await user.click(await screen.findByRole("button", { name: asset.fileName }));
    fireEvent.keyDown(window, { key: "f" });
    const filmstrip = await screen.findByLabelText("胶片栏");
    await waitFor(() => expect(api.fetchPreview).toHaveBeenCalledWith(secondAsset.id, "original"));
    expect(
      api.fetchPreview.mock.calls.filter(
        (call) => call[0] === secondAsset.id && call[1] === "original",
      ),
    ).toHaveLength(1);

    await user.click(within(filmstrip).getByRole("button", { name: secondAsset.fileName }));
    await waitFor(() =>
      expect(screen.getByAltText(secondAsset.fileName)).toHaveAttribute(
        "src",
        `data:image/jpeg;base64,original-${secondAsset.id}`,
      ),
    );
    expect(
      api.fetchPreview.mock.calls.filter(
        (call) => call[0] === secondAsset.id && call[1] === "original",
      ),
    ).toHaveLength(1);
  });

  it("returns to the grid at the photo on screen across every single-preview route", async () => {
    const user = userEvent.setup();
    const previewAssets = Array.from({ length: 24 }, (_, index) => ({
      ...asset,
      id: 7_200 + index,
      fileName: `深网格-${index}.png`,
      relativePath: `深网格-${index}.png`,
      absolutePath: `C:\\fixtures\\中文 图库\\深网格-${index}.png`,
    }));
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: previewAssets,
      total: previewAssets.length,
      page: 1,
      pageSize: 200,
    });
    render(<App />);

    const firstCard = await screen.findByRole("button", { name: previewAssets[0].fileName });
    await user.click(firstCard);
    await user.click(screen.getByRole("button", { name: `选择 ${previewAssets[0].fileName}` }));
    const gridResults = document.querySelector<HTMLElement>(".grid-workspace-results");
    expect(gridResults).not.toBeNull();
    if (!gridResults) throw new Error("grid results are missing");
    Object.defineProperties(gridResults, {
      clientHeight: {
        configurable: true,
        get: () => (gridResults.closest(".grid-workspace-shell")?.hasAttribute("hidden") ? 0 : 600),
      },
      clientWidth: {
        configurable: true,
        get: () =>
          gridResults.closest(".grid-workspace-shell")?.hasAttribute("hidden") ? 0 : 1_000,
      },
      scrollHeight: {
        configurable: true,
        get: () =>
          gridResults.closest(".grid-workspace-shell")?.hasAttribute("hidden") ? 0 : 4_000,
      },
      scrollTop: { configurable: true, writable: true, value: 300 },
    });
    fireEvent.scroll(gridResults);

    // Mirrors VirtualAssetGrid's layoutFor() and its scrollToIndex effect: the
    // grid centers the row of the photo that was on screen.
    const expectedScrollTopFor = (index: number) => {
      const columns = Number(gridResults.style.getPropertyValue("--grid-column-count")) || 1;
      const contentWidth = 1_000 - 2 * 10;
      const cardWidth = Math.max(1, (contentWidth - 10 * (columns - 1)) / columns);
      const cardHeight = cardWidth * 0.75 + 46 + 2;
      const rowPitch = cardHeight + 10;
      const row = Math.floor(Math.max(0, Math.min(previewAssets.length - 1, index)) / columns);
      return Math.max(0, Math.min(4_000, 10 + row * rowPitch - 600 / 2));
    };

    const expectGridAt = async (index: number) => {
      await waitFor(() => {
        expect(document.querySelector(".grid-workspace-results")).toBe(gridResults);
        expect(document.querySelector(".grid-workspace-shell")).not.toHaveAttribute("hidden");
      });
      await waitFor(() =>
        expect(gridResults.scrollTop).toBeCloseTo(expectedScrollTopFor(index), 4),
      );
      expect(document.querySelector(".selection-count")).toHaveTextContent("已选择 1 张");
    };

    await user.click(screen.getByRole("button", { name: "单图预览" }));
    expect(document.querySelector(".grid-workspace-shell")).toHaveAttribute("hidden");
    const spacer = document.querySelector<HTMLElement>(".virtual-asset-grid");
    expect(spacer?.style.height).toBeTruthy();
    const preservedSpacerHeight = spacer?.style.height;
    await waitFor(() => expect(spacer?.style.height).toBe(preservedSpacerHeight));
    fireEvent.keyDown(window, { key: "g" });
    await expectGridAt(0);

    // Paging deep into the filmstrip and coming back must land further down.
    fireEvent.keyDown(window, { key: "f" });
    await waitFor(() => expect(document.querySelector(".single-workspace")).not.toBeNull());
    for (let step = 0; step < 20; step += 1) {
      fireEvent.keyDown(window, { key: "ArrowRight" });
    }
    await waitFor(() =>
      expect(screen.getByRole("heading", { name: previewAssets[20].fileName })).toBeInTheDocument(),
    );
    fireEvent.keyDown(window, { key: "g" });
    await expectGridAt(20);

    const activeCard = await screen.findByRole("button", { name: previewAssets[0].fileName });
    await user.click(activeCard);
    fireEvent.keyDown(activeCard, { key: "Enter" });
    await waitFor(() => expect(document.querySelector(".single-workspace")).not.toBeNull());
    fireEvent.keyDown(window, { key: "Escape" });
    await expectGridAt(0);

    fireEvent.doubleClick(await screen.findByRole("button", { name: previewAssets[0].fileName }));
    await waitFor(() => expect(document.querySelector(".single-workspace")).not.toBeNull());
    await user.click(screen.getByRole("button", { name: "网格视图" }));
    await expectGridAt(0);
  });

  it("starts changed preview queries at the top of their new grid", async () => {
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, secondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    render(<App />);

    await screen.findByRole("button", { name: asset.fileName });
    const previousResults = document.querySelector<HTMLElement>(".grid-workspace-results");
    expect(previousResults).not.toBeNull();
    if (!previousResults) throw new Error("grid results are missing");
    Object.defineProperties(previousResults, {
      clientHeight: { configurable: true, value: 600 },
      scrollHeight: { configurable: true, value: 2_400 },
      scrollTop: { configurable: true, writable: true, value: 720 },
    });
    fireEvent.scroll(previousResults);

    fireEvent.keyDown(window, { key: "f" });
    await waitFor(() => expect(document.querySelector(".single-workspace")).not.toBeNull());
    fireEvent.change(screen.getByLabelText("排序"), { target: { value: "brightness" } });
    fireEvent.keyDown(window, { key: "g" });

    await waitFor(() => {
      const currentResults = document.querySelector<HTMLElement>(".grid-workspace-results");
      expect(currentResults).not.toBe(previousResults);
      expect(currentResults?.scrollTop).toBe(0);
    });
  });

  it("uses Space for the active or focused grid photo without changing the active photo", async () => {
    const user = userEvent.setup();
    const tileAsset: AssetListItem = {
      ...asset,
      id: 1811,
      classification: {
        ...emptyEffectiveClassification(),
        primaryCategory: {
          auto: "photo_other",
          manual: null,
          effective: "photo_other",
          source: "auto",
        },
        auxiliaryTags: {
          auto: ["cat", "dog", "vehicle"],
          manualAdditions: [],
          manualRemovals: [],
          effective: ["cat", "dog", "vehicle"],
          source: "auto",
        },
      },
    };
    const focusedAsset = { ...secondAsset, id: 1812 };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [tileAsset, focusedAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    render(<App />);

    fireEvent.change(screen.getByLabelText("排序"), { target: { value: "file_name" } });
    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({ sort: "file_name" }),
      ),
    );

    const firstCard = await screen.findByRole("button", { name: tileAsset.fileName });
    const secondCard = screen.getByRole("button", { name: focusedAsset.fileName });
    expect(firstCard).toHaveAttribute("aria-keyshortcuts", "Space");
    expect(within(firstCard).queryByText(/亮度|对比度|饱和度/)).not.toBeInTheDocument();
    expect(within(firstCard).queryByText("其他（含抽象）")).not.toBeInTheDocument();
    expect(within(firstCard).getByText("猫")).toBeInTheDocument();
    expect(within(firstCard).getByText("狗")).toBeInTheDocument();
    expect(within(firstCard).queryByText("车辆")).not.toBeInTheDocument();
    expect(firstCard.querySelector(".asset-metrics")).toBeNull();
    expect(firstCard.querySelector(".asset-color-palette")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: `选择 ${tileAsset.fileName}` })).toHaveAttribute(
      "title",
      "选择（空格）",
    );

    await user.click(firstCard);

    const bodySpace = new KeyboardEvent("keydown", {
      bubbles: true,
      cancelable: true,
      key: " ",
    });
    act(() => document.body.dispatchEvent(bodySpace));
    expect(bodySpace.defaultPrevented).toBe(true);
    expect(
      await screen.findByRole("button", { name: `取消选择 ${tileAsset.fileName}` }),
    ).toHaveAttribute("aria-pressed", "true");

    secondCard.focus();
    const focusedSpace = new KeyboardEvent("keydown", {
      bubbles: true,
      cancelable: true,
      key: " ",
    });
    act(() => secondCard.dispatchEvent(focusedSpace));
    expect(focusedSpace.defaultPrevented).toBe(true);
    expect(
      await screen.findByRole("button", { name: `取消选择 ${focusedAsset.fileName}` }),
    ).toHaveAttribute("aria-pressed", "true");
    expect(firstCard).toHaveAttribute("aria-current", "true");
    expect(secondCard).not.toHaveAttribute("aria-current", "true");

    const repeatedSpace = new KeyboardEvent("keydown", {
      bubbles: true,
      cancelable: true,
      key: " ",
      repeat: true,
    });
    act(() => secondCard.dispatchEvent(repeatedSpace));
    expect(repeatedSpace.defaultPrevented).toBe(true);
    expect(await screen.findByText("已选择 2 张")).toBeInTheDocument();
  });

  it("preserves batch selection while opening and paging single preview", async () => {
    const user = userEvent.setup();
    const thirdAsset = { ...asset, id: 14, fileName: "第三张.png" };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset, secondAsset, thirdAsset], total: 3, page: 1, pageSize: 200 });
    render(<App />);
    const first = await screen.findByRole("button", { name: asset.fileName });
    const second = screen.getByRole("button", { name: secondAsset.fileName });
    fireEvent.keyDown(first, { key: " " });
    fireEvent.keyDown(second, { key: " " });
    expect(await screen.findByText("已选择 2 张")).toBeInTheDocument();
    await user.click(first);
    fireEvent.keyDown(first, { key: "f" });
    await screen.findByLabelText("胶片栏");
    fireEvent.keyDown(window, { key: "ArrowRight" });
    await screen.findByRole("heading", { name: secondAsset.fileName });
    fireEvent.keyDown(window, { key: "ArrowRight" });
    await screen.findByRole("heading", { name: thirdAsset.fileName });
    fireEvent.keyDown(window, { key: "f" });
    expect(screen.getByText("已选择 2 张")).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "3" });
    const dialog = await screen.findByRole("dialog", { name: "确认批量评分" });
    expect(dialog).toHaveTextContent("2 张");
    expect(dialog).toHaveTextContent("3 星");
    await user.click(within(dialog).getByRole("button", { name: "取消" }));
    expect(api.applyBatchRating).not.toHaveBeenCalled();
    fireEvent.keyDown(window, { key: "3" });
    await user.click(within(await screen.findByRole("dialog", { name: "确认批量评分" })).getByRole("button", { name: "确认评分" }));
    await waitFor(() => expect(api.applyBatchRating).toHaveBeenCalledWith([asset.id, secondAsset.id], { rating: 3 }));
  });

  it("focuses filmstrip photos without changing selection and toggles only the focused photo", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset, secondAsset], total: 2, page: 1, pageSize: 200 });
    render(<App />);
    const first = await screen.findByRole("button", { name: asset.fileName });
    fireEvent.keyDown(first, { key: " " });
    await user.dblClick(first);
    const strip = await screen.findByLabelText("胶片栏");
    const firstTile = within(strip).getByRole("button", { name: asset.fileName });
    const secondTile = within(strip).getByRole("button", { name: secondAsset.fileName });
    await user.click(secondTile);
    expect(secondTile).toHaveAttribute("aria-current", "true");
    expect(firstTile).toHaveAttribute("aria-pressed", "true");
    expect(secondTile).toHaveAttribute("aria-pressed", "false");
    fireEvent.keyDown(secondTile, { key: " " });
    expect(secondTile).toHaveAttribute("aria-pressed", "true");
    expect(await screen.findByText("已选择 2 张")).toBeInTheDocument();
    fireEvent.keyDown(secondTile, { key: " ", repeat: true });
    expect(secondTile).toHaveAttribute("aria-pressed", "true");
    secondTile.focus();
    fireEvent.keyDown(secondTile, { key: "ArrowLeft" });
    await waitFor(() => expect(firstTile).toHaveAttribute("aria-current", "true"));
    expect(document.querySelector(".single-workspace")).toHaveFocus();
    fireEvent.keyDown(document.activeElement!, { key: " " });
    expect(firstTile).toHaveAttribute("aria-pressed", "false");
    expect(secondTile).toHaveAttribute("aria-pressed", "true");
  });
  it("keeps Space native on selection controls and inactive outside the library", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);

    await screen.findByRole("button", { name: asset.fileName });
    const selectionButton = screen.getByRole("button", { name: `选择 ${asset.fileName}` });
    selectionButton.focus();
    const controlSpace = new KeyboardEvent("keydown", {
      bubbles: true,
      cancelable: true,
      key: " ",
    });
    act(() => selectionButton.dispatchEvent(controlSpace));
    expect(controlSpace.defaultPrevented).toBe(false);
    expect(selectionButton).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(selectionButton);
    expect(screen.getByRole("button", { name: `取消选择 ${asset.fileName}` })).toHaveAttribute(
      "aria-pressed",
      "true",
    );

    const searchInput = screen.getByRole("textbox", { name: "搜索图片" });
    searchInput.focus();
    const inputSpace = new KeyboardEvent("keydown", {
      bubbles: true,
      cancelable: true,
      key: " ",
    });
    act(() => searchInput.dispatchEvent(inputSpace));
    expect(inputSpace.defaultPrevented).toBe(false);
    expect(screen.getByRole("button", { name: `取消选择 ${asset.fileName}` })).toHaveAttribute(
      "aria-pressed",
      "true",
    );

    await user.click(screen.getByRole("button", { name: "打开设置" }));
    const settings = screen.getByRole("dialog", { name: "设置" });
    const dialogSpace = new KeyboardEvent("keydown", {
      bubbles: true,
      cancelable: true,
      key: " ",
    });
    act(() => settings.dispatchEvent(dialogSpace));
    expect(dialogSpace.defaultPrevented).toBe(false);
    expect(screen.getByRole("button", { name: `取消选择 ${asset.fileName}` })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    await user.click(within(settings).getByRole("button", { name: "完成" }));

    await user.click(screen.getByRole("button", { name: "整理预览" }));
    const organizationSpace = new KeyboardEvent("keydown", {
      bubbles: true,
      cancelable: true,
      key: " ",
    });
    act(() => document.body.dispatchEvent(organizationSpace));
    expect(organizationSpace.defaultPrevented).toBe(false);
    expect(screen.getByRole("radio", { name: "只复制已选图片 1" })).toBeChecked();
  });

  it("renders four compact file facts and omits an empty shooting-information section", async () => {
    const user = userEvent.setup();
    const metadataAsset: AssetListItem = {
      ...asset,
      id: 1831,
      captureTime: null,
      cameraMake: null,
      cameraModel: null,
      lensModel: null,
      exposureTime: null,
      aperture: null,
      iso: null,
      focalLength: null,
      width: null,
      height: null,
    };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [metadataAsset],
      total: 1,
      page: 1,
      pageSize: 200,
    });
    render(<App />);

    await user.click(await screen.findByRole("button", { name: metadataAsset.fileName }));
    const details = await screen.findByRole("complementary", { name: "图片详情" });
    const fileFacts = details.querySelector<HTMLElement>(".file-property-list");
    expect(fileFacts).not.toBeNull();
    expect(fileFacts?.querySelectorAll("dt")).toHaveLength(4);
    expect(within(fileFacts as HTMLElement).getByText("格式")).toBeInTheDocument();
    expect(within(fileFacts as HTMLElement).getByText("尺寸")).toBeInTheDocument();
    expect(within(fileFacts as HTMLElement).getByText("大小")).toBeInTheDocument();
    expect(within(fileFacts as HTMLElement).getByText("拍摄时间")).toBeInTheDocument();
    expect(within(fileFacts as HTMLElement).getByText("暂无")).toBeInTheDocument();
    expect(within(details).queryByText("拍摄信息")).not.toBeInTheDocument();
    expect(within(details).getByText("影调与色彩")).toBeInTheDocument();
  });

  it("opens single preview when a focused gallery card receives Enter", async () => {
    const user = userEvent.setup();
    const enterAsset = { ...asset, id: 912 };
    const enterSecondAsset = { ...secondAsset, id: 913 };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [enterAsset, enterSecondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    render(<App />);

    const assetCard = await screen.findByRole("button", { name: enterAsset.fileName });
    await user.click(assetCard);
    const enterEvent = new KeyboardEvent("keydown", {
      bubbles: true,
      cancelable: true,
      key: "Enter",
    });
    assetCard.dispatchEvent(enterEvent);

    expect(enterEvent.defaultPrevented).toBe(true);
    await waitFor(() => expect(document.querySelector(".single-workspace")).not.toBeNull());
  });

  it("keeps text editing and modified/composing keydowns out of global shortcuts", async () => {
    const user = userEvent.setup();
    const textAsset = { ...asset, id: 812 };
    const textSecondAsset = { ...secondAsset, id: 813 };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [textAsset, textSecondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    render(<App />);

    const assetCard = await screen.findByRole("button", { name: textAsset.fileName });
    await user.click(assetCard);
    const searchInput = screen.getByRole("textbox", { name: "搜索图片" });

    fireEvent.keyDown(searchInput, { key: "Enter" });
    expect(document.querySelector(".single-workspace")).toBeNull();

    api.updateAssetRating.mockClear();
    for (const modifier of ["ctrlKey", "metaKey", "altKey"] as const) {
      fireEvent.keyDown(assetCard, { key: "3", [modifier]: true });
    }
    const preventedEvent = new KeyboardEvent("keydown", {
      bubbles: true,
      cancelable: true,
      key: "3",
    });
    preventedEvent.preventDefault();
    window.dispatchEvent(preventedEvent);
    window.dispatchEvent(
      new KeyboardEvent("keydown", {
        bubbles: true,
        cancelable: true,
        isComposing: true,
        key: "3",
      }),
    );
    expect(api.updateAssetRating).not.toHaveBeenCalled();

    fireEvent.keyDown(window, { key: "f" });
    await waitFor(() =>
      expect(screen.getByRole("heading", { name: textAsset.fileName })).toBeInTheDocument(),
    );
    searchInput.focus();
    fireEvent.keyDown(searchInput, { key: "ArrowRight" });
    expect(screen.getByRole("heading", { name: textAsset.fileName })).toBeInTheDocument();
  });

  it("keeps the settings layer above gallery shortcuts and restores its trigger focus", async () => {
    const user = userEvent.setup();
    const settingsAsset = { ...asset, id: 822 };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [settingsAsset],
      total: 1,
      page: 1,
      pageSize: 200,
    });
    render(<App />);

    const trigger = await screen.findByRole("button", { name: "打开设置" });
    await user.click(trigger);
    const dialog = screen.getByRole("dialog", { name: "设置" });
    await waitFor(() => expect(dialog.contains(document.activeElement)).toBe(true));

    api.updateAssetRating.mockClear();
    document.body.focus();
    fireEvent.keyDown(window, { key: "3" });
    expect(api.updateAssetRating).not.toHaveBeenCalled();

    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: "设置" })).not.toBeInTheDocument(),
    );
    expect(trigger).toHaveFocus();
  });

  it("consumes filter Escape without clearing selection or leaving the gallery", async () => {
    const user = userEvent.setup();
    const filterAsset = { ...asset, id: 832 };
    const filterSecondAsset = { ...secondAsset, id: 833 };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [filterAsset, filterSecondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    render(<App />);

    const assetCard = await screen.findByRole("button", { name: filterAsset.fileName });
    await user.click(assetCard);
    await user.click(screen.getByRole("button", { name: "选择 " + filterAsset.fileName }));
    await user.click(screen.getByRole("button", { name: "筛选" }));
    const filterDialog = screen.getByRole("dialog", { name: "当前条件" });
    const escape = new KeyboardEvent("keydown", {
      bubbles: true,
      cancelable: true,
      key: "Escape",
    });
    act(() => filterDialog.dispatchEvent(escape));

    expect(escape.defaultPrevented).toBe(true);
    expect(screen.queryByRole("dialog", { name: "当前条件" })).not.toBeInTheDocument();
    expect(screen.getByText("已选择 1 张")).toBeInTheDocument();
    expect(screen.getByLabelText("图片网格")).toBeInTheDocument();
  });

  it("restores a library, renders the grid, and opens details", async () => {
    const user = userEvent.setup();
    const restoredAsset = { ...asset, id: 18_001 };
    api.fetchSemanticStatus.mockResolvedValue({
      status: "ready",
      message: "ready",
      model: {
        name: "SigLIP2-SO400M-Patch14-384",
        version: "test",
        analysisVersion: "test",
        license: "Apache-2.0",
        installed: true,
        modelSizeBytes: 378_000_135,
        modelSha256: "test",
        supportedBackends: ["cpu"],
      },
      selectedBackend: "cpu",
    });
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [restoredAsset], total: 1, page: 1, pageSize: 200 });
    render(<App />);

    expect(screen.queryByLabelText("题材模型")).not.toBeInTheDocument();
    const assetButton = await screen.findByRole("button", { name: "晚霞.png" });
    const galleryActions = screen.getByRole("group", { name: "图库操作" });
    const galleryActionButtons = within(galleryActions).getAllByRole("button");
    expect(galleryActionButtons.at(-1)).toHaveTextContent("分析");
    expect(galleryActionButtons.at(-1)).toHaveClass("topbar-analysis-action");
    expect(await screen.findByText("1200 × 800")).toBeInTheDocument();
    expect(assetButton).not.toHaveAttribute("aria-current");
    await user.click(assetButton);

    expect(screen.getByRole("complementary", { name: "图片详情" })).toBeInTheDocument();
    expect(screen.getByText("直方图")).toBeInTheDocument();
    expect(screen.getByText("强调色")).toBeInTheDocument();
    expect(screen.getByText("面积色")).toBeInTheDocument();
    const histogramChannels = screen.getByRole("group", { name: "直方图通道" });
    expect(histogramChannels).toBeInTheDocument();
    expect(within(histogramChannels).getByRole("button", { name: "显示全部通道" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(within(histogramChannels).getByRole("button", { name: "显示L通道" })).toHaveAttribute(
      "aria-pressed",
      "false",
    );
    await user.click(within(histogramChannels).getByRole("button", { name: "显示R通道" }));
    expect(within(histogramChannels).getByRole("button", { name: "显示L通道" })).toHaveAttribute(
      "aria-pressed",
      "false",
    );
    expect(within(histogramChannels).getByRole("button", { name: "显示R通道" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    await user.click(within(histogramChannels).getByRole("button", { name: "显示全部通道" }));
    expect(within(histogramChannels).getByRole("button", { name: "显示全部通道" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.getByRole("button", { name: "重新分析此图片" })).toHaveClass(
      "primary-action",
      "detail-reanalyze-action",
    );
    expect(await screen.findByRole("button", { name: "分析" })).toBeInTheDocument();
    await waitFor(() => expect(assetButton).toHaveAttribute("aria-current", "true"));
    expect(screen.getByText("1200 × 800")).toBeInTheDocument();
    expect(screen.getByText("#D76A52")).toBeInTheDocument();
    await waitFor(() => expect(api.fetchThumbnail).toHaveBeenCalledWith(restoredAsset.id));
  });

  it("subscribes to model status before fetching snapshots and keeps newer events", async () => {
    let resolveSemanticSnapshot: ((status: SemanticRuntimeStatus) => void) | undefined;
    api.fetchSemanticStatus.mockImplementation(() => {
      expect(semanticStatusListener).toBeDefined();
      expect(subjectStatusListener).toBeDefined();
      return new Promise<SemanticRuntimeStatus>((resolve) => {
        resolveSemanticSnapshot = resolve;
      });
    });
    render(<App />);

    await waitFor(() => expect(api.fetchSemanticStatus).toHaveBeenCalledOnce());
    expect(semanticStatusListener).toBeDefined();
    expect(subjectStatusListener).toBeDefined();
    act(() => {
      semanticStatusListener?.(semanticRuntimeStatus("loading", "cpu", "正在准备题材模型"));
    });
    expect(screen.getByText(/题材模型准备中/)).toBeInTheDocument();

    await act(async () => {
      resolveSemanticSnapshot?.(semanticRuntimeStatus("ready", "cpu"));
      await Promise.resolve();
    });
    expect(screen.getByText(/题材模型准备中/)).toBeInTheDocument();
  });

  it("shows model preparation errors and retries preparation from the status action", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchSemanticStatus.mockResolvedValue(
      semanticRuntimeStatus("error", null, "weights unavailable"),
    );
    render(<App />);

    const actionGroup = await screen.findByRole("group", { name: "图库操作" });
    await waitFor(() =>
      expect(within(actionGroup).getByRole("status")).toHaveTextContent(
        "题材模型准备失败：weights unavailable",
      ),
    );
    await user.click(await screen.findByRole("button", { name: "重试模型准备" }));
    await waitFor(() =>
      expect(api.prepareSemanticModel).toHaveBeenCalledWith("siglip2-base", "cpu"),
    );
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: "重试模型准备" })).not.toBeInTheDocument(),
    );
    expect(screen.getByRole("button", { name: "分析" })).toBeInTheDocument();
  });

  it("offers model retry when runtime recovery reports runtime_unavailable", async () => {
    api.fetchSemanticStatus.mockResolvedValue(
      semanticRuntimeStatus("runtime_unavailable", "cpu", "CPU fallback failed"),
    );
    render(<App />);

    const actions = await screen.findByRole("group", { name: "图库操作" });
    await waitFor(() =>
      expect(within(actions).getByRole("status")).toHaveTextContent(
        "题材模型运行时不可用：CPU fallback failed",
      ),
    );
    expect(within(actions).getByRole("button", { name: "重试模型准备" })).toBeEnabled();
  });

  it("distinguishes status lookup failures from model preparation failures", async () => {
    const user = userEvent.setup();
    api.fetchSemanticStatus.mockRejectedValue(new Error("status endpoint offline"));
    render(<App />);

    const actions = await screen.findByRole("group", { name: "图库操作" });
    await waitFor(() =>
      expect(within(actions).getByRole("status")).toHaveTextContent(
        "题材模型状态读取失败：status endpoint offline",
      ),
    );
    await user.click(within(actions).getByRole("button", { name: "重试模型准备" }));
    await waitFor(() =>
      expect(api.prepareSemanticModel).toHaveBeenCalledWith("siglip2-base", "cpu"),
    );
    await waitFor(() => expect(within(actions).queryByRole("status")).not.toBeInTheDocument());
  });

  it("ignores repeated analysis clicks while model preparation is pending", async () => {
    api.fetchLibraries.mockResolvedValue([library]);
    let resolvePreparation: ((status: SemanticRuntimeStatus) => void) | undefined;
    api.prepareSemanticModel.mockImplementationOnce(
      () =>
        new Promise<SemanticRuntimeStatus>((resolve) => {
          resolvePreparation = resolve;
        }),
    );
    render(<App />);
    await waitFor(() => expect(api.fetchSemanticStatus).toHaveBeenCalledOnce());
    const analyzeButton = await screen.findByRole("button", { name: "分析" });

    act(() => {
      fireEvent.click(analyzeButton);
      fireEvent.click(analyzeButton);
    });
    await waitFor(() => expect(api.prepareSemanticModel).toHaveBeenCalledOnce());
    expect(analyzeButton).toBeDisabled();

    await act(async () => {
      resolvePreparation?.(semanticRuntimeStatus("ready", "cpu"));
      await Promise.resolve();
    });
    await waitFor(() => expect(api.startSemanticAnalysis).toHaveBeenCalledOnce());
  });

  it("re-prepares for a GPU setting changed while CPU preparation is in flight", async () => {
    const user = userEvent.setup();
    // Version 2 settings keep an explicit `false` as a user choice, so this
    // test starts from CPU and turns GPU acceleration on mid-flight.
    window.localStorage.setItem(
      "photo-organizer-settings",
      JSON.stringify({ settingsVersion: 2, gpuAccelerationEnabled: false }),
    );
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchGpuCapabilities.mockResolvedValue({
      status: "ready",
      message: "独立 GPU 可用",
      adapters: [],
      selectedAdapterIndex: 0,
      dedicatedGpuAvailable: true,
      recommendedAnalysisBatchSize: 8,
      highCapacityBatchCeiling: 0,
      adapterMemory: null,
      directml: { id: "directml", state: "ready", message: "ready" },
    });
    let resolveCpuPreparation: ((status: SemanticRuntimeStatus) => void) | undefined;
    api.prepareSemanticModel
      .mockImplementationOnce(
        () =>
          new Promise<SemanticRuntimeStatus>((resolve) => {
            resolveCpuPreparation = resolve;
          }),
      )
      .mockResolvedValueOnce(semanticRuntimeStatus("ready", "direct_ml"));
    render(<App />);
    await waitFor(() => expect(api.fetchSemanticStatus).toHaveBeenCalledOnce());
    await user.click(await screen.findByRole("button", { name: "分析" }));
    await waitFor(() =>
      expect(api.prepareSemanticModel).toHaveBeenNthCalledWith(1, "siglip2-base", "cpu"),
    );

    await user.click(screen.getByRole("button", { name: "打开设置" }));
    const settings = screen.getByRole("dialog", { name: "设置" });
    await user.click(within(settings).getByRole("tab", { name: /处理/ }));
    await user.click(within(settings).getByRole("checkbox", { name: "启用 GPU 加速" }));
    await act(async () => {
      resolveCpuPreparation?.(semanticRuntimeStatus("ready", "cpu"));
      await Promise.resolve();
    });

    await waitFor(() =>
      expect(api.prepareSemanticModel).toHaveBeenNthCalledWith(2, "siglip2-base", "direct_ml"),
    );
    await waitFor(() => expect(api.startSemanticAnalysis).toHaveBeenCalledOnce());
    expect(api.startSemanticAnalysis).toHaveBeenCalledWith(
      library.id,
      false,
      expect.objectContaining({ batchSize: 4 }),
    );
  });

  it("defers GPU preparation after cancellation until the next explicit analysis", async () => {
    const user = userEvent.setup();
    window.localStorage.setItem(
      "photo-organizer-settings",
      JSON.stringify({ settingsVersion: 2, gpuAccelerationEnabled: false }),
    );
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchSemanticStatus.mockResolvedValue(semanticRuntimeStatus("ready", "cpu"));
    api.fetchGpuCapabilities.mockResolvedValue({
      status: "ready",
      message: "独立 GPU 可用",
      adapters: [],
      selectedAdapterIndex: 0,
      dedicatedGpuAvailable: true,
      recommendedAnalysisBatchSize: 8,
      highCapacityBatchCeiling: 0,
      adapterMemory: null,
      directml: { id: "directml", state: "ready", message: "ready" },
    });
    api.prepareSemanticModel.mockResolvedValue(semanticRuntimeStatus("ready", "direct_ml"));
    api.prepareSubjectModel.mockResolvedValue({
      status: "ready",
      message: "ready",
      model: {
        name: "PicoDet-S-COCO",
        version: "test",
        analysisVersion: "test",
        license: "Apache-2.0",
        installed: true,
        modelSizeBytes: 1,
        modelSha256: "test",
        supportedBackends: ["cpu", "direct_ml"],
      },
      faceModel: {
        name: "YuNet-FaceDetector",
        version: "test",
        analysisVersion: "test",
        license: "MIT",
        installed: true,
        modelSizeBytes: 1,
        modelSha256: "test",
        supportedBackends: ["cpu", "direct_ml"],
      },
      selectedBackend: "direct_ml",
    });
    render(<App />);
    await waitFor(() => expect(api.fetchSemanticStatus).toHaveBeenCalledOnce());
    await waitFor(() => expect(api.fetchGpuCapabilities).toHaveBeenCalledOnce());
    await waitFor(() => expect(semanticProgressListener).toBeDefined());
    expect(api.prepareSemanticModel).not.toHaveBeenCalled();

    const runningProgress: SemanticProgress = {
      jobId: "semantic-1",
      libraryId: library.id,
      status: "running",
      total: 2,
      processed: 0,
      completed: 0,
      failed: 0,
      skipped: 0,
      currentAssetId: null,
      currentPath: null,
      executionBackend: "cpu",
      modelName: "SigLIP2",
      modelVersion: "test",
      error: null,
    };
    act(() => semanticProgressListener?.(runningProgress));
    await user.click(await screen.findByRole("button", { name: "查看后台任务" }));
    await user.click(screen.getByRole("button", { name: "取消" }));
    expect(api.cancelSemanticAnalysis).toHaveBeenCalledWith("semantic-1");
    act(() => semanticProgressListener?.({ ...runningProgress, status: "cancelled" }));
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: "查看后台任务" })).not.toBeInTheDocument(),
    );

    await user.click(screen.getByRole("button", { name: "打开设置" }));
    const settings = screen.getByRole("dialog", { name: "设置" });
    await user.click(within(settings).getByRole("tab", { name: /处理/ }));
    await user.click(within(settings).getByRole("checkbox", { name: "启用 GPU 加速" }));

    expect(api.prepareSemanticModel).not.toHaveBeenCalled();
    expect(api.prepareSubjectModel).not.toHaveBeenCalled();
    expect(api.startSemanticAnalysis).not.toHaveBeenCalled();
    expect(
      within(settings).getByText("Provider 已就绪；更改将在下一次分析时应用"),
    ).toBeInTheDocument();
    expect(within(settings).getByRole("checkbox", { name: "启用 GPU 加速" })).toBeChecked();
    expect(
      JSON.parse(window.localStorage.getItem("photo-organizer-settings") ?? "{}"),
    ).toHaveProperty("gpuAccelerationEnabled", true);

    await user.click(within(settings).getByRole("button", { name: "完成" }));
    await user.click(await screen.findByRole("button", { name: "分析" }));

    await waitFor(() => {
      expect(api.prepareSemanticModel).toHaveBeenCalledWith("siglip2-base", "direct_ml");
      expect(api.prepareSubjectModel).toHaveBeenCalledWith("direct_ml");
      expect(api.startSemanticAnalysis).toHaveBeenCalledWith(
        library.id,
        false,
        expect.objectContaining({ batchSize: 4 }),
      );
    });
  });

  it("defers CPU fallback preparation until the next analysis without retrying DirectML", async () => {
    const user = userEvent.setup();
    window.localStorage.setItem(
      "photo-organizer-settings",
      JSON.stringify({ gpuAccelerationEnabled: true }),
    );
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchGpuCapabilities.mockResolvedValue({
      status: "ready",
      message: "独立 GPU 可用",
      adapters: [],
      selectedAdapterIndex: 0,
      dedicatedGpuAvailable: true,
      recommendedAnalysisBatchSize: 8,
      highCapacityBatchCeiling: 0,
      adapterMemory: null,
      directml: { id: "directml", state: "ready", message: "ready" },
    });
    api.prepareSemanticModel.mockImplementation((_modelId: string, backend: string) =>
      Promise.resolve(semanticRuntimeStatus("ready", backend)),
    );
    api.startSemanticAnalysis
      .mockResolvedValueOnce({ jobId: "semantic-gpu" })
      .mockResolvedValueOnce({ jobId: "semantic-cpu" });
    render(<App />);
    await waitFor(() => expect(api.fetchSemanticStatus).toHaveBeenCalledOnce());
    const analyzeButton = await screen.findByRole("button", { name: "分析" });
    await waitFor(() => expect(analyzeButton).toBeEnabled());
    await user.click(analyzeButton);
    await waitFor(() => expect(api.startSemanticAnalysis).toHaveBeenCalledOnce());
    await waitFor(() => expect(semanticProgressListener).toBeDefined());

    act(() => {
      semanticProgressListener?.({
        jobId: "semantic-gpu",
        libraryId: library.id,
        status: "running",
        total: 2,
        processed: 0,
        completed: 0,
        failed: 0,
        skipped: 0,
        currentAssetId: null,
        currentPath: null,
        executionBackend: "cpu",
        modelName: "SigLIP2",
        modelVersion: "test",
        error: null,
      });
    });
    act(() => {
      semanticProgressListener?.({
        jobId: "semantic-gpu",
        libraryId: library.id,
        status: "completed",
        total: 2,
        processed: 2,
        completed: 2,
        failed: 0,
        skipped: 0,
        currentAssetId: null,
        currentPath: null,
        executionBackend: "cpu",
        modelName: "SigLIP2",
        modelVersion: "test",
        error: null,
      });
    });

    await waitFor(() => expect(screen.getByRole("button", { name: "分析" })).toBeEnabled());
    expect(api.prepareSemanticModel.mock.calls.map(([, backend]) => backend)).toEqual([
      "direct_ml",
    ]);
    await user.click(screen.getByRole("button", { name: "分析" }));
    await waitFor(() =>
      expect(api.prepareSemanticModel).toHaveBeenCalledWith("siglip2-base", "cpu"),
    );
    await waitFor(() => expect(api.startSemanticAnalysis).toHaveBeenCalledTimes(2));
    expect(api.prepareSemanticModel.mock.calls.map(([, backend]) => backend)).toEqual([
      "direct_ml",
      "cpu",
    ]);
  });

  it("uses shared responsive control geometry for model retry and analysis", async () => {
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchSemanticStatus.mockResolvedValue(
      semanticRuntimeStatus("error", null, "weights unavailable"),
    );
    render(<App />);

    const actions = await screen.findByRole("group", { name: "图库操作" });
    const retryButton = await within(actions).findByRole("button", { name: "重试模型准备" });
    const analyzeButton = within(actions).getByRole("button", { name: "分析" });
    const status = within(actions).getByRole("status");
    expect(retryButton).toHaveClass("topbar-model-control", "topbar-model-retry-action");
    expect(analyzeButton).toHaveClass("topbar-model-control", "topbar-analysis-action");
    expect(retryButton.parentElement).toBe(analyzeButton.parentElement);
    expect(status).toHaveClass("topbar-model-status");
    expect(status).toHaveAttribute("title", expect.stringContaining("weights unavailable"));
  });

  it("loads SigLIP 2 when analysis is requested before the model is ready", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);

    await user.click(await screen.findByRole("button", { name: "分析" }));

    await waitFor(() =>
      expect(api.prepareSemanticModel).toHaveBeenCalledWith("siglip2-base", "cpu"),
    );
  });

  it("refreshes the grid and sidebar category counts after a manual classification change", async () => {
    const user = userEvent.setup();
    const classifiedAsset = {
      ...asset,
      classification: {
        revision: 1,
        primaryCategory: {
          auto: "portrait",
          manual: null,
          effective: "portrait",
          source: "auto" as const,
        },
        auxiliaryTags: {
          auto: [],
          manualAdditions: [],
          manualRemovals: [],
          effective: [],
          source: "none" as const,
        },
        tone: {
          auto: "balanced",
          manual: null,
          effective: "balanced",
          source: "auto" as const,
        },
        dominantColorCategories: {
          auto: ["orange"],
          manual: null,
          effective: ["orange"],
          source: "auto" as const,
        },
        saturationLevel: {
          auto: "high",
          manual: null,
          effective: "high",
          source: "auto" as const,
        },
      },
    };
    const updatedAsset = {
      ...classifiedAsset,
      classification: {
        ...classifiedAsset.classification,
        revision: 2,
        primaryCategory: {
          auto: "portrait",
          manual: "photo_landscape",
          effective: "photo_landscape",
          source: "manual" as const,
        },
      },
    };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [classifiedAsset],
      total: 1,
      page: 1,
      pageSize: 200,
    });
    api.fetchAssetDetail.mockResolvedValue(classifiedAsset);
    api.fetchSemanticCatalog.mockResolvedValue([
      {
        id: "portrait",
        displayName: "人像",
        categoryGroup: "scene",
        threshold: 0.2,
        isPrimaryCategory: true,
        taxonomyVersion: "photo-organizer-taxonomy-v2",
      },
      {
        id: "landscape",
        displayName: "风景",
        categoryGroup: "scene",
        threshold: 0.2,
        isPrimaryCategory: true,
        taxonomyVersion: "photo-organizer-taxonomy-v2",
      },
    ]);
    api.fetchClassificationRegistry.mockResolvedValue([
      {
        id: "primary_category",
        displayName: "拍摄题材",
        kind: "single",
        filterable: true,
        supportsManualOverride: true,
        supportsRestoreAuto: true,
      },
    ]);
    api.fetchSemanticGroups.mockResolvedValue([
      { labelId: "portrait", displayName: "人像", categoryGroup: "scene", assetCount: 1 },
    ]);
    api.updateClassificationOverride.mockImplementation(async () => {
      api.fetchAssetDetail.mockResolvedValue(updatedAsset);
      return updatedAsset;
    });

    render(<App />);
    const assetButton = await screen.findByRole("button", { name: "晚霞.png" });
    await user.click(assetButton);
    const details = await screen.findByRole("complementary", { name: "图片详情" });
    await user.click(within(details).getByRole("button", { name: "手动修改" }));
    await waitFor(() => expect(api.fetchSemanticGroups).toHaveBeenCalled());
    const groupRequestCount = api.fetchSemanticGroups.mock.calls.length;

    const primarySelect = within(details).getAllByRole("combobox")[0];
    await user.selectOptions(primarySelect, "photo_landscape");
    await user.click(within(details).getByRole("button", { name: "保存" }));
    await waitFor(() =>
      expect(api.updateClassificationOverride).toHaveBeenCalledWith(
        12,
        "primary_category",
        "photo_landscape",
      ),
    );

    await waitFor(() =>
      expect(api.fetchSemanticGroups.mock.calls.length).toBeGreaterThan(groupRequestCount),
    );
    await waitFor(() => expect(api.fetchAssets.mock.calls.length).toBeGreaterThan(1));
  });

  it("opens the query review context without exposing the unavailable Faces tab", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);

    await screen.findByRole("button", { name: "晚霞.png" });
    await user.click(screen.getByRole("button", { name: "AI 搜索" }));

    const workflow = screen.getByRole("region", { name: "查找与审阅" });
    expect(workflow).toBeInTheDocument();
    expect(within(workflow).getByText("AI 搜索")).toBeInTheDocument();
    expect(within(workflow).getByText("本地语义检索")).toBeInTheDocument();
    expect(screen.queryByRole("navigation", { name: "工作流工具" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Faces" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "查找与审阅" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "AI 搜索" })).toHaveClass("is-active");
    expect(within(workflow).getByRole("textbox", { name: "本地 AI 搜索" })).toHaveFocus();
    expect(screen.getByRole("button", { name: "关闭 AI 搜索" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "查找与审阅" })).toHaveClass(
      "workflow-workspace-floating-search",
    );
    expect(screen.queryByRole("separator", { name: "调整查找与审阅高度" })).not.toBeInTheDocument();

    await user.click(within(workflow).getByRole("button", { name: "关闭 AI 搜索" }));
    expect(screen.queryByRole("textbox", { name: "本地 AI 搜索" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "AI 搜索" })).not.toHaveClass("is-active");
  });

  it("keeps the main grid and detail context visible while opening a review tool", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, secondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    render(<App />);

    const firstSelection = await screen.findByRole("button", { name: "选择 晚霞.png" });
    const secondSelection = screen.getByRole("button", { name: "选择 海边.png" });
    await user.click(firstSelection);
    fireEvent.click(secondSelection, { ctrlKey: true });
    await user.click(screen.getByRole("button", { name: "比较" }));

    expect(screen.getByRole("region", { name: "查找与审阅" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "图片网格" })).toBeInTheDocument();
    expect(screen.getByRole("complementary", { name: "图片详情" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "双图 / 四图比较" })).toBeInTheDocument();
    expect(screen.queryByRole("navigation", { name: "工作流工具" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "返回图库" }));
    expect(screen.queryByRole("heading", { name: "双图 / 四图比较" })).not.toBeInTheDocument();
    expect(screen.getByRole("region", { name: "图片网格" })).toBeInTheDocument();
  });

  it("keeps compare previews independent and retries only the failed image", async () => {
    const user = userEvent.setup();
    let firstAttemptFailed = false;
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, secondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    api.fetchPreview.mockImplementation((assetId: number) => {
      if (assetId === 12 && !firstAttemptFailed) {
        firstAttemptFailed = true;
        return Promise.reject(new Error("fixture preview failure"));
      }
      return Promise.resolve("data:image/jpeg;base64,ZmFrZQ==");
    });
    render(<App />);

    await screen.findByRole("button", { name: "选择 晚霞.png" });
    await user.click(screen.getByRole("button", { name: "选择 晚霞.png" }));
    fireEvent.click(screen.getByRole("button", { name: "选择 海边.png" }), { ctrlKey: true });
    await user.click(screen.getByRole("button", { name: "比较" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("这张图片的预览加载失败");
    expect(screen.getByAltText("比较图片 13")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "重试预览" })).toBeInTheDocument();
    expect(api.fetchPreview).toHaveBeenCalledTimes(2);

    await user.click(screen.getByRole("button", { name: "重试预览" }));
    expect(await screen.findByAltText("比较图片 12")).toBeInTheDocument();
    expect(api.fetchPreview).toHaveBeenCalledTimes(3);
    expect(api.fetchPreview.mock.calls.map(([id]) => id)).toEqual([12, 13, 12]);

    const secondFigure = screen.getByAltText("比较图片 13").closest("figure");
    expect(secondFigure).not.toBeNull();
    fireEvent.error(screen.getByAltText("比较图片 13"));
    expect(within(secondFigure as HTMLElement).getByRole("alert")).toHaveTextContent(
      "这张图片的预览加载失败",
    );
    await user.click(within(secondFigure as HTMLElement).getByRole("button", { name: "重试预览" }));
    expect(
      await within(secondFigure as HTMLElement).findByAltText("比较图片 13"),
    ).toBeInTheDocument();
    expect(api.fetchPreview.mock.calls.map(([id]) => id)).toEqual([12, 13, 12, 13]);
  });

  it("falls back to the screen preview and retries when the original fails", async () => {
    const user = userEvent.setup();
    const screenSource = "data:image/jpeg;base64,c2NyZWVu";
    const originalSource = "data:image/jpeg;base64,b3JpZ2luYWw=";
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    api.fetchPreview.mockImplementation((_assetId: number, tier: string) => {
      if (tier === "original") {
        return api.fetchPreview.mock.calls.filter((call) => call[1] === "original").length === 1
          ? Promise.reject(new Error("fixture original preview failure"))
          : Promise.resolve(originalSource);
      }
      return Promise.resolve(screenSource);
    });
    render(<App />);

    await screen.findByRole("button", { name: "晚霞.png" });
    await user.click(screen.getByRole("button", { name: "单图预览" }));
    await waitFor(() => expect(api.fetchPreview).toHaveBeenCalledWith(12, "original"));
    const previewImage = await screen.findByAltText(asset.fileName);
    expect(previewImage).toHaveAttribute("src", screenSource);
    expect(await screen.findByRole("alert")).toHaveTextContent("当前显示屏幕预览");
    expect(screen.getByRole("button", { name: "重试原图" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "重试原图" }));
    await waitFor(() =>
      expect(
        api.fetchPreview.mock.calls.filter((call) => call[0] === 12 && call[1] === "original"),
      ).toHaveLength(2),
    );
    await waitFor(() =>
      expect(screen.getByAltText(asset.fileName)).toHaveAttribute("src", originalSource),
    );
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("does not show screen-preview failures after the original is displayed", async () => {
    const originalSource = "data:image/jpeg;base64,b3JpZ2luYWw=";
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    api.fetchPreview.mockImplementation((_assetId: number, tier: string) =>
      tier === "original"
        ? Promise.resolve(originalSource)
        : Promise.reject(new Error("fixture screen preview failure")),
    );
    render(<App />);

    await screen.findByRole("button", { name: asset.fileName });
    fireEvent.keyDown(window, { key: "f" });
    await waitFor(() =>
      expect(screen.getByAltText(asset.fileName)).toHaveAttribute("src", originalSource),
    );
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "重试预览" })).not.toBeInTheDocument();
  });

  it("times out a pending original request and retries with a fresh request", async () => {
    const screenSource = "data:image/jpeg;base64,c2NyZWVu";
    const originalSource = "data:image/jpeg;base64,b3JpZ2luYWwtcmV0cnk=";
    let resolveFirstOriginal: ((source: string) => void) | undefined;
    let originalRequestCount = 0;
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    api.fetchPreview.mockImplementation((_assetId: number, tier: string) => {
      if (tier === "original") {
        originalRequestCount += 1;
        if (originalRequestCount === 1) {
          return new Promise<string>((resolve) => {
            resolveFirstOriginal = resolve;
          });
        }
        return Promise.resolve(originalSource);
      }
      return Promise.resolve(screenSource);
    });
    render(<App />);
    await screen.findByRole("button", { name: "晚霞.png" });
    vi.useFakeTimers();
    try {
      fireEvent.keyDown(window, { key: "f" });
      await act(async () => {
        await Promise.resolve();
        await Promise.resolve();
      });
      expect(api.fetchPreview).toHaveBeenCalledWith(12, "original");
      expect(screen.getByText("正在加载原图…")).toBeInTheDocument();

      await act(async () => {
        vi.advanceTimersByTime(15_000);
        await Promise.resolve();
      });
      expect(screen.getByRole("alert")).toHaveTextContent("当前显示屏幕预览");
      fireEvent.click(screen.getByRole("button", { name: "重试原图" }));
      await act(async () => {
        await Promise.resolve();
        await Promise.resolve();
      });
      expect(originalRequestCount).toBe(2);
      expect(screen.getByAltText(asset.fileName)).toHaveAttribute("src", originalSource);

      await act(async () => {
        resolveFirstOriginal?.("data:image/jpeg;base64,bGF0ZS1zdGFsZS1vcmlnaW5hbA==");
        await Promise.resolve();
      });
      expect(screen.getByAltText(asset.fileName)).toHaveAttribute("src", originalSource);

      fireEvent.keyDown(window, { key: "Escape" });
      expect(screen.getByLabelText("图片网格")).toBeInTheDocument();
      fireEvent.keyDown(window, { key: "f" });
      await act(async () => {
        await Promise.resolve();
        await Promise.resolve();
      });
      expect(screen.getByAltText(asset.fileName)).toHaveAttribute("src", originalSource);
      expect(originalRequestCount).toBe(2);
    } finally {
      vi.useRealTimers();
    }
  });

  it("ignores original responses after quick navigation and closing the viewer", async () => {
    const user = userEvent.setup();
    const firstScreen = "data:image/jpeg;base64,c2NyZWVuLTEy";
    const secondScreen = "data:image/jpeg;base64,c2NyZWVuLTEz";
    const pendingOriginals = new Map<number, (source: string) => void>();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, secondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    api.fetchPreview.mockImplementation((assetId: number, tier: string) => {
      if (tier === "original") {
        return new Promise<string>((resolve) => pendingOriginals.set(assetId, resolve));
      }
      return Promise.resolve(assetId === asset.id ? firstScreen : secondScreen);
    });
    render(<App />);

    await screen.findByRole("button", { name: asset.fileName });
    fireEvent.keyDown(window, { key: "f" });
    await waitFor(() => expect(api.fetchPreview).toHaveBeenCalledWith(asset.id, "original"));
    await waitFor(() =>
      expect(screen.getByAltText(asset.fileName)).toHaveAttribute("src", firstScreen),
    );

    const filmstrip = await screen.findByLabelText("胶片栏");
    await user.click(within(filmstrip).getByRole("button", { name: secondAsset.fileName }));
    await waitFor(() => expect(api.fetchPreview).toHaveBeenCalledWith(secondAsset.id, "original"));
    await waitFor(() =>
      expect(screen.getByAltText(secondAsset.fileName)).toHaveAttribute("src", secondScreen),
    );

    await act(async () => {
      pendingOriginals.get(asset.id)?.("data:image/jpeg;base64,c3RhbGUtMTI=");
      await Promise.resolve();
    });
    expect(screen.getByAltText(secondAsset.fileName)).toHaveAttribute("src", secondScreen);

    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(screen.getByLabelText("图片网格")).toBeInTheDocument());
    await act(async () => {
      pendingOriginals.get(secondAsset.id)?.("data:image/jpeg;base64,c3RhbGUtMTM=");
      await Promise.resolve();
    });
    expect(document.querySelector(".zoom-stage .preview-image")).toBeNull();
  });

  it("keeps the preview image element when the source tier changes", async () => {
    const screenSource = "data:image/jpeg;base64,c2NyZWVuLTEy";
    const originalSource = "data:image/jpeg;base64,b3JpZ2luYWwtMTI=";
    let resolveOriginal: ((source: string) => void) | undefined;
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset],
      total: 1,
      page: 1,
      pageSize: 200,
    });
    api.fetchPreview.mockImplementation((_assetId: number, tier: string) => {
      if (tier === "original") {
        return new Promise<string>((resolve) => {
          resolveOriginal = resolve;
        });
      }
      return Promise.resolve(screenSource);
    });
    render(<App />);

    await screen.findByRole("button", { name: asset.fileName });
    fireEvent.keyDown(window, { key: "f" });
    await waitFor(() =>
      expect(screen.getByAltText(asset.fileName)).toHaveAttribute("src", screenSource),
    );

    const previewImage = screen.getByAltText(asset.fileName);

    await act(async () => {
      resolveOriginal?.(originalSource);
      await Promise.resolve();
    });
    await waitFor(() =>
      expect(screen.getByAltText(asset.fileName)).toHaveAttribute("src", originalSource),
    );
    // Promoting the tier must only swap `src`: a freshly created node paints one
    // frame of the pre-decoded original at its own size before the box settles.
    expect(screen.getByAltText(asset.fileName)).toBe(previewImage);
  });

  it("keeps the placeholder in the preview box while a new asset loads", async () => {
    const user = userEvent.setup();
    // thumbnailSource keeps module-level thumbnail/preview caches keyed by asset
    // id, and they survive between tests in this file. Reusing the shared
    // fixtures would let an earlier test pre-fill them, so the placeholder this
    // test asserts on would never be needed. Use ids no other test touches.
    const placeholderFirst: AssetListItem = {
      ...asset,
      id: 9101,
      absolutePath: "C:\\fixtures\\中文 图库\\占位首图.png",
      relativePath: "占位首图.png",
      fileName: "占位首图.png",
    };
    const placeholderSecond: AssetListItem = {
      ...asset,
      id: 9102,
      absolutePath: "C:\\fixtures\\中文 图库\\占位次图.png",
      relativePath: "占位次图.png",
      fileName: "占位次图.png",
    };
    const pendingThumbnails = new Map<number, (source: string) => void>();
    const pendingPreviews = new Map<string, (source: string) => void>();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [placeholderFirst, placeholderSecond],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    api.fetchThumbnail.mockImplementation(
      (assetId: number) =>
        new Promise<string>((resolve) => {
          pendingThumbnails.set(assetId, resolve);
        }),
    );
    api.fetchPreview.mockImplementation(
      (assetId: number, tier: string) =>
        new Promise<string>((resolve) => {
          pendingPreviews.set(`${assetId}:${tier}`, resolve);
        }),
    );
    render(<App />);

    await screen.findByRole("button", { name: placeholderFirst.fileName });
    fireEvent.keyDown(window, { key: "f" });

    const originalRect = HTMLElement.prototype.getBoundingClientRect;
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (
      this: HTMLElement,
    ) {
      if (this.classList?.contains("zoom-stage")) {
        return {
          x: 0,
          y: 0,
          left: 0,
          top: 0,
          right: 1600,
          bottom: 1000,
          width: 1600,
          height: 1000,
          toJSON: () => ({}),
        } as DOMRect;
      }
      return originalRect.call(this);
    });

    await act(async () => {
      pendingThumbnails.get(placeholderFirst.id)?.("data:image/jpeg;base64,THUMB12");
      await Promise.resolve();
    });
    expect(screen.getByAltText(placeholderFirst.fileName)).toBeInTheDocument();

    const filmstrip = await screen.findByLabelText("胶片栏");
    await user.click(within(filmstrip).getByRole("button", { name: placeholderSecond.fileName }));

    // No source has arrived for the new asset yet.  The placeholder must already
    // occupy the preview box, otherwise the stage-filling thumbnail makes the
    // preview jump up to the stage and back down to the fit size.
    const fallback = document.querySelector(".preview-thumbnail-fallback");
    expect(fallback).not.toBeNull();
    const fallbackStyle = fallback?.getAttribute("style");
    expect(fallbackStyle).toContain("width:");

    await act(async () => {
      pendingThumbnails.get(placeholderSecond.id)?.("data:image/jpeg;base64,THUMB13");
      await Promise.resolve();
    });
    expect(document.querySelector(".preview-thumbnail-fallback")).toBeNull();
    expect(screen.getByAltText(placeholderSecond.fileName).getAttribute("style")).toBe(
      fallbackStyle,
    );
  });

  it("preserves an explicit selection or query scope through organization preview and back", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);

    await screen.findByRole("button", { name: "晚霞.png" });
    await user.click(screen.getByRole("button", { name: "选择 晚霞.png" }));
    await user.click(screen.getByRole("button", { name: "整理预览" }));

    expect(screen.getByRole("region", { name: "安全复制预览工作区" })).toBeInTheDocument();
    expect(screen.getByText("已选择 1 张")).toBeInTheDocument();
    expect(screen.getByText("1", { selector: ".library-stat strong" })).toBeInTheDocument();
    expect(screen.queryByRole("group", { name: "选择操作" })).not.toBeInTheDocument();
    expect(screen.queryByRole("group", { name: "浏览控制" })).not.toBeInTheDocument();
    expect(screen.queryByRole("group", { name: "图库操作" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "返回图库" }));
    expect(screen.getByRole("region", { name: "图片网格" })).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "选择操作" })).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "浏览控制" })).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "图库操作" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "取消选择 晚霞.png" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );

    await user.click(screen.getByRole("button", { name: "清除选择" }));
    await user.click(screen.getByRole("button", { name: "整理预览" }));
    expect(screen.getByText("全部匹配 1 张")).toBeInTheDocument();
  });

  it("keeps the explicit selection when adding images to collections", async () => {
    const user = userEvent.setup();
    const collection = {
      id: 3,
      name: "旅行",
      description: "",
      createdAt: "2026-08-06T10:00:00Z",
      updatedAt: "2026-08-06T10:00:00Z",
      assetCount: 0,
      parentCollectionId: null,
      collectionKind: "manual" as const,
      systemKey: null,
      displayOrder: 1,
    };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    api.fetchCollections.mockResolvedValue([collection]);
    api.addAssetsToCollections.mockResolvedValue([collection]);
    render(<App />);

    await screen.findByRole("button", { name: "晚霞.png" });
    await user.click(screen.getByRole("button", { name: "选择 晚霞.png" }));
    const trigger = screen.getByRole("button", { name: "加入收藏" });
    await user.click(trigger);

    const dialog = screen.getByRole("dialog", { name: "加入收藏" });
    const initialChoice = within(dialog).getByRole("checkbox", { name: /旅行/ });
    await waitFor(() => expect(initialChoice).toHaveFocus());
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "加入收藏" })).not.toBeInTheDocument();
    await waitFor(() => expect(trigger).toHaveFocus());

    await user.click(trigger);
    const reopenedDialog = screen.getByRole("dialog", { name: "加入收藏" });
    await user.click(within(reopenedDialog).getByRole("checkbox", { name: /旅行/ }));
    await user.click(within(reopenedDialog).getByRole("button", { name: "确定" }));

    expect(api.addAssetsToCollections).toHaveBeenCalledWith([3], [asset.id]);
    expect(screen.getByRole("button", { name: "清除选择" })).toBeInTheDocument();
  });

  it("right-click collection actions target an unselected thumbnail and preserve selection", async () => {
    const user = userEvent.setup();
    const collection = {
      id: 3,
      name: "旅行",
      description: "",
      createdAt: "2026-08-06T10:00:00Z",
      updatedAt: "2026-08-06T10:00:00Z",
      assetCount: 0,
      parentCollectionId: null,
      collectionKind: "manual" as const,
      systemKey: null,
      displayOrder: 1,
    };
    const contextAsset = { ...asset, id: 13, fileName: "未选中.png", relativePath: "未选中.png" };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, contextAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    api.fetchCollections.mockResolvedValue([collection]);
    api.addAssetsToCollections.mockResolvedValue([collection]);
    render(<App />);

    await screen.findByRole("button", { name: asset.fileName });
    await user.click(screen.getByRole("button", { name: `选择 ${asset.fileName}` }));
    fireEvent.contextMenu(screen.getByRole("button", { name: contextAsset.fileName }), {
      clientX: 100,
      clientY: 100,
    });
    const menu = screen.getByRole("menu", { name: "图片操作" });
    expect(within(menu).queryByRole("menuitem", { name: "清除选择" })).not.toBeInTheDocument();
    await user.click(within(menu).getByRole("menuitem", { name: "加入收藏" }));

    const dialog = screen.getByRole("dialog", { name: "加入收藏" });
    await user.click(within(dialog).getByRole("checkbox", { name: /旅行/ }));
    await user.click(within(dialog).getByRole("button", { name: "确定" }));

    expect(api.addAssetsToCollections).toHaveBeenCalledWith([collection.id], [contextAsset.id]);
    expect(screen.getByRole("button", { name: "取消选择 晚霞.png" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  });

  it("right-click remove acts only on its thumbnail inside an eligible collection", async () => {
    const user = userEvent.setup();
    const collection = {
      id: 3,
      name: "旅行",
      description: "",
      createdAt: "2026-08-06T10:00:00Z",
      updatedAt: "2026-08-06T10:00:00Z",
      assetCount: 2,
      parentCollectionId: null,
      collectionKind: "manual" as const,
      systemKey: null,
      displayOrder: 1,
    };
    const contextAsset = { ...asset, id: 13, fileName: "未选中.png", relativePath: "未选中.png" };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, contextAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    api.fetchCollections.mockResolvedValue([collection]);
    api.fetchBrowseNodes.mockResolvedValue([
      { kind: "collection", collection, children: [] },
      { kind: "source", library, children: [] },
    ]);
    render(<App />);

    await screen.findByTitle(collection.name);
    await user.click(screen.getByTitle(collection.name));
    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({
          filter: expect.objectContaining({ collectionId: collection.id }),
        }),
      ),
    );
    await user.click(screen.getByRole("button", { name: `选择 ${asset.fileName}` }));
    fireEvent.contextMenu(screen.getByRole("button", { name: contextAsset.fileName }), {
      clientX: 100,
      clientY: 100,
    });
    const menu = screen.getByRole("menu", { name: "图片操作" });
    await user.click(within(menu).getByRole("menuitem", { name: "移出收藏" }));

    await waitFor(() =>
      expect(api.removeAssetsFromCollection).toHaveBeenCalledWith(collection.id, [contextAsset.id]),
    );
    expect(screen.getByRole("button", { name: `取消选择 ${asset.fileName}` })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  });

  it("keeps user-created libraries visible when the semantic group query fails", async () => {
    const collection = {
      id: 3,
      name: "旅行",
      description: "",
      createdAt: "2026-08-06T10:00:00Z",
      updatedAt: "2026-08-06T10:00:00Z",
      assetCount: 2,
      parentCollectionId: null,
      collectionKind: "manual" as const,
      systemKey: null,
      displayOrder: 1,
    };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset],
      total: 1,
      page: 1,
      pageSize: 200,
    });
    api.fetchCollections.mockResolvedValue([collection]);
    api.fetchBrowseNodes.mockResolvedValue([
      { kind: "collection", collection, children: [] },
      { kind: "source", library, children: [] },
    ]);
    // The grouping query is unrelated to the library tree and must never be able
    // to hide it.
    api.fetchSemanticGroups.mockRejectedValue(new Error("semantic groups unavailable"));

    render(<App />);

    expect(await screen.findByTitle(collection.name)).toBeInTheDocument();
  });

  it("falls back to the collection list when the browse tree request fails", async () => {
    const collection = {
      id: 4,
      name: "情侣相册",
      description: "",
      createdAt: "2026-08-06T10:00:00Z",
      updatedAt: "2026-08-06T10:00:00Z",
      assetCount: 0,
      parentCollectionId: null,
      collectionKind: "manual" as const,
      systemKey: null,
      displayOrder: 1,
    };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset],
      total: 1,
      page: 1,
      pageSize: 200,
    });
    api.fetchCollections.mockResolvedValue([collection]);
    api.fetchBrowseNodes.mockRejectedValue(new Error("browse tree unavailable"));

    render(<App />);

    expect(await screen.findByTitle(collection.name)).toBeInTheDocument();
  });

  it("keeps the current selection while focusing a search result in the detail panel", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, secondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    api.searchLocalImages.mockResolvedValue({
      query: "海边",
      normalizedQuery: "海边",
      embeddedAssetCount: 2,
      items: [{ ...secondAsset, similarity: 0.94 }],
    });
    render(<App />);

    await screen.findByRole("button", { name: "晚霞.png" });
    await user.click(screen.getByRole("button", { name: "选择 晚霞.png" }));
    await user.click(screen.getByRole("button", { name: "AI 搜索" }));

    const workflow = screen.getByRole("region", { name: "查找与审阅" });
    const searchInput = within(workflow).getByRole("textbox", { name: "本地 AI 搜索" });
    await user.type(searchInput, "海边");
    await user.click(within(workflow).getByRole("button", { name: "本地搜索" }));
    await within(workflow).findByText("模型查询：海边 · 已分析 2 张");
    await user.click(within(workflow).getByRole("button", { name: /^海边\.png 94%$/ }));

    expect(screen.getByRole("button", { name: "取消选择 晚霞.png" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(within(workflow).getByText(/显式选择范围/)).toBeInTheDocument();
  });

  it("lets search results share selection and manual marks with the main gallery", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, secondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    api.searchLocalImages.mockResolvedValue({
      query: "海边",
      normalizedQuery: "海边",
      embeddedAssetCount: 2,
      items: [{ ...secondAsset, similarity: 0.94 }],
    });
    render(<App />);

    await screen.findByRole("button", { name: "晚霞.png" });
    await user.click(screen.getByRole("button", { name: "AI 搜索" }));
    const workflow = screen.getByRole("region", { name: "查找与审阅" });
    const searchInput = within(workflow).getByRole("textbox", { name: "本地 AI 搜索" });
    await user.type(searchInput, "海边");
    await user.click(within(workflow).getByRole("button", { name: "本地搜索" }));
    await within(workflow).findByText("模型查询：海边 · 已分析 2 张");

    await user.click(within(workflow).getByRole("button", { name: "选择 海边.png" }));
    await user.click(within(workflow).getByRole("button", { name: "3 星" }));
    await user.click(within(workflow).getByRole("button", { name: "蓝色" }));

    expect(within(workflow).getByRole("button", { name: "取消选择 海边.png" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(api.updateAssetRating).toHaveBeenCalledWith(secondAsset.id, 3);
    expect(api.updateAssetColorLabel).toHaveBeenCalledWith(secondAsset.id, "blue");
  });

  it("returns a double-clicked search result to its focused card in the gallery", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, secondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    api.searchLocalImages.mockResolvedValue({
      query: "海边",
      normalizedQuery: "海边",
      embeddedAssetCount: 2,
      items: [{ ...secondAsset, similarity: 0.94 }],
    });
    render(<App />);

    await screen.findByRole("button", { name: "晚霞.png" });
    await user.click(screen.getByRole("button", { name: "AI 搜索" }));
    const workflow = screen.getByRole("region", { name: "查找与审阅" });
    const searchInput = within(workflow).getByRole("textbox", { name: "本地 AI 搜索" });
    await user.type(searchInput, "海边");
    await user.click(within(workflow).getByRole("button", { name: "本地搜索" }));
    await within(workflow).findByText("模型查询：海边 · 已分析 2 张");

    await user.dblClick(within(workflow).getByRole("button", { name: /^海边\.png 94%$/ }));

    await waitFor(() => {
      expect(screen.queryByRole("textbox", { name: "本地 AI 搜索" })).not.toBeInTheDocument();
      expect(screen.getByRole("button", { name: "海边.png" })).toHaveAttribute(
        "aria-current",
        "true",
      );
    });
  });

  it("renames a manual collection from the unified library tree", async () => {
    const user = userEvent.setup();
    const collection = {
      id: 3,
      name: "旅行",
      description: "",
      createdAt: "2026-08-06T10:00:00Z",
      updatedAt: "2026-08-06T10:00:00Z",
      assetCount: 1,
      parentCollectionId: null,
      collectionKind: "manual" as const,
      systemKey: null,
      displayOrder: 1,
    };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchCollections.mockResolvedValue([collection]);
    api.fetchBrowseNodes.mockResolvedValue([
      { kind: "collection", collection, children: [] },
      { kind: "source", library, children: [] },
    ]);
    api.renameCollection.mockResolvedValue({ ...collection, name: "旅途" });
    render(<App />);

    await screen.findByTitle("旅行");
    await user.click(screen.getByRole("button", { name: "旅行收藏夹菜单" }));
    await user.click(screen.getByRole("button", { name: "重命名" }));

    const dialog = screen.getByRole("dialog", { name: "重命名收藏夹" });
    const input = within(dialog).getByRole("textbox", { name: "收藏夹名称" });
    await user.clear(input);
    await user.type(input, "旅途");
    await user.click(within(dialog).getByRole("button", { name: "确定" }));

    await waitFor(() => expect(api.renameCollection).toHaveBeenCalledWith(3, "旅途"));
  });
  it("makes favorites and collections browse sources without replacing the main grid", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    api.fetchBrowseNodes.mockResolvedValue([
      {
        kind: "collection",
        collection: {
          id: 100,
          name: "默认收藏",
          description: "",
          createdAt: "2026-08-06T10:00:00Z",
          updatedAt: "2026-08-06T10:00:00Z",
          assetCount: 1,
          parentCollectionId: null,
          collectionKind: "system_favorites",
          systemKey: "default_favorites",
          displayOrder: -1,
        },
        children: [],
      },
    ]);
    render(<App />);

    await screen.findByRole("button", { name: "晚霞.png" });
    await user.click(screen.getByTitle("默认收藏"));

    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({
          libraryId: null,
          filter: expect.objectContaining({ favoriteOnly: true, collectionId: null }),
        }),
      ),
    );
    const sourceButton = screen.getByTitle(library.sourcePath);
    const favoriteButton = document.querySelector<HTMLButtonElement>(
      "button.nav-row[title='默认收藏']",
    );
    expect(favoriteButton).not.toBeNull();
    expect(favoriteButton).toHaveClass("is-active");
    expect(sourceButton).not.toHaveClass("is-active");
    expect(document.querySelector(".app-identity strong")).toHaveTextContent("默认收藏");
    expect(screen.getByRole("region", { name: "图片网格" })).toBeInTheDocument();
    expect(screen.getByRole("complementary", { name: "图片详情" })).toBeInTheDocument();

    await user.click(sourceButton);
    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({
          libraryId: library.id,
          filter: expect.objectContaining({ favoriteOnly: false, collectionId: null }),
        }),
      ),
    );
    expect(favoriteButton).not.toHaveClass("is-active");
    expect(sourceButton).toHaveClass("is-active");
    expect(document.querySelector(".app-identity strong")).toHaveTextContent(library.name);
  });

  it("exposes all photos as a browse source backed by the all-root query", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);

    await screen.findByRole("button", { name: "晚霞.png" });
    const allPhotosButton = screen.getByRole("button", { name: "全部照片" });
    await user.click(allPhotosButton);

    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({
          libraryId: null,
          filter: expect.objectContaining({ favoriteOnly: false, collectionId: null }),
        }),
      ),
    );
    expect(allPhotosButton).toHaveClass("is-active");
    expect(document.querySelector(".app-identity strong")).toHaveTextContent("全部照片");
    expect(screen.getByRole("region", { name: "图片网格" })).toBeInTheDocument();
    expect(screen.queryByText("选择图库后可筛选")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "整理预览" }));
    expect(screen.getByRole("region", { name: "安全复制预览工作区" })).toBeInTheDocument();
    expect(screen.getByText("全部匹配 1 张")).toBeInTheDocument();
  });

  it("applies the photographic tone and capture-date ranges from the sidebar", async () => {
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);

    await screen.findByRole("button", { name: "晚霞.png" });
    expect(screen.getByText("影调与颜色")).toBeInTheDocument();
    expect(screen.getByText("影调范围")).toBeInTheDocument();
    expect(screen.queryByText("来源")).not.toBeInTheDocument();
    const sidebarFilterArea = document.querySelector(".sidebar-filter-area");
    expect(sidebarFilterArea?.firstElementChild).toHaveClass("sidebar-tone-color-section");
    expect(sidebarFilterArea?.querySelector(".sidebar-source-section")).toBeNull();
    expect(screen.queryByText("亮度 / 饱和度")).not.toBeInTheDocument();
    expect(screen.queryByText("0% — 100%")).not.toBeInTheDocument();
    expect(screen.getByText("最暗")).toBeInTheDocument();
    expect(screen.getByText("最亮")).toBeInTheDocument();
    expect(screen.getByText("近灰阶")).toBeInTheDocument();
    expect(screen.getByText("高彩")).toBeInTheDocument();

    // The native inputs live behind the 自定义 calendar, so open it first.
    fireEvent.click(screen.getByRole("button", { name: "自定义" }));

    act(() => {
      fireEvent.change(screen.getByRole("slider", { name: "亮度最低百分比" }), {
        target: { value: "25" },
      });
      fireEvent.change(screen.getByLabelText("拍摄日期开始"), {
        target: { value: "2026-01-01" },
      });
    });

    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({
          filter: expect.objectContaining({
            brightnessMin: 0.25,
            brightnessMax: null,
            capturedFrom: "2026-01-01",
            capturedTo: null,
          }),
        }),
      ),
    );
    expect(screen.queryByText(/当前显示：/)).not.toBeInTheDocument();
  });

  it("picks a capture-date range by clicking days in the sidebar calendar", async () => {
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);

    await screen.findByRole("button", { name: "晚霞.png" });
    fireEvent.click(screen.getByRole("button", { name: "自定义" }));

    // The calendar follows whatever range is already applied.
    fireEvent.change(screen.getByLabelText("拍摄日期开始"), {
      target: { value: "2026-03-01" },
    });
    await waitFor(() => expect(screen.getByText("2026年3月")).toBeInTheDocument());
    expect(screen.getByText("再点一天作为结束日期")).toBeInTheDocument();

    // With a start and no end, a later day closes the range.
    fireEvent.click(screen.getByRole("button", { name: "2026年3月10日" }));
    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({
          filter: expect.objectContaining({
            capturedFrom: "2026-03-01",
            capturedTo: "2026-03-10",
          }),
        }),
      ),
    );
    expect(screen.getByText("2026/03/01 — 2026/03/10")).toBeInTheDocument();

    // A complete range makes the next click a brand new start.
    fireEvent.click(screen.getByRole("button", { name: "2026年3月5日" }));
    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({
          filter: expect.objectContaining({ capturedFrom: "2026-03-05", capturedTo: null }),
        }),
      ),
    );
    expect(screen.getByRole("button", { name: "自定义" })).toHaveClass("is-active");

    // A preset takes the range back and unmarks 自定义.
    fireEvent.click(screen.getByRole("button", { name: "今天" }));
    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({
          filter: expect.objectContaining({
            capturedFrom: expect.stringMatching(/^\d{4}-\d{2}-\d{2}$/),
            capturedTo: expect.stringMatching(/^\d{4}-\d{2}-\d{2}$/),
          }),
        }),
      ),
    );
    expect(screen.getByRole("button", { name: "今天" })).toHaveClass("is-active");
    expect(screen.getByRole("button", { name: "自定义" })).not.toHaveClass("is-active");
  });

  it("keeps the main context and selection while reviewing duplicate groups", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, secondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    api.fetchDuplicateGroups.mockResolvedValue([
      {
        fingerprint: "duplicate-fingerprint",
        assets: [asset, secondAsset],
        totalBytes: asset.fileSize + secondAsset.fileSize,
        reclaimableBytes: secondAsset.fileSize,
      },
    ]);
    render(<App />);

    await screen.findByRole("button", { name: "选择 晚霞.png" });
    await user.click(screen.getByRole("button", { name: "选择 晚霞.png" }));
    fireEvent.click(screen.getByRole("button", { name: "选择 海边.png" }), { ctrlKey: true });
    await user.click(screen.getByRole("button", { name: "重复审阅" }));

    expect(await screen.findByRole("heading", { name: "精确重复审阅" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "图片网格" })).toBeInTheDocument();
    expect(screen.getByRole("complementary", { name: "图片详情" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "返回图库" }));
    expect(screen.getByRole("button", { name: "取消选择 晚霞.png" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  });

  it("opens similar search from a focused photo without requiring a selection", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, secondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    api.fetchSimilarAssetSearch.mockResolvedValue({
      dimension: "color",
      items: [{ ...secondAsset, similarity: 0.91 }],
      candidateCount: 1,
      omittedCount: 0,
      truncated: false,
    });
    render(<App />);

    await user.click(await screen.findByRole("button", { name: "晚霞.png" }));
    await screen.findByRole("button", { name: "选择 晚霞.png" });
    expect(api.fetchSimilarAssetSearch).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "找相似" }));

    const workflow = screen.getByRole("region", { name: "查找与审阅" });
    await within(workflow).findByRole("button", { name: /海边\.png 颜色分 0\.91/ });
    expect(api.fetchSimilarAssetSearch).toHaveBeenCalledWith(library.id, asset.id, "color");
    expect(screen.getByRole("button", { name: "选择 晚霞.png" })).toHaveAttribute(
      "aria-pressed",
      "false",
    );
    expect(within(workflow).getAllByText("当前图库").length).toBeGreaterThan(0);
  });

  it("keeps the explicit selection while focusing a similar-image result", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, secondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    api.fetchSimilarAssetSearch.mockResolvedValue({
      dimension: "color",
      items: [{ ...secondAsset, similarity: 0.91 }],
      candidateCount: 1,
      omittedCount: 0,
      truncated: false,
    });
    render(<App />);

    await screen.findByRole("button", { name: "选择 晚霞.png" });
    await user.click(screen.getByRole("button", { name: "选择 晚霞.png" }));
    await user.click(screen.getByRole("button", { name: "找相似" }));
    const workflow = screen.getByRole("region", { name: "查找与审阅" });
    await within(workflow).findByRole("button", { name: /海边\.png 颜色分 0\.91/ });
    await user.click(within(workflow).getByRole("button", { name: /海边\.png 颜色分 0\.91/ }));

    expect(screen.getByRole("button", { name: "取消选择 晚霞.png" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(within(workflow).getAllByText("当前图库").length).toBeGreaterThan(0);
  });

  it("keeps a multi-selection when moving from similar review to compare", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, secondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    api.fetchSimilarAssetSearch.mockResolvedValue({
      dimension: "color",
      items: [{ ...secondAsset, similarity: 0.91 }],
      candidateCount: 1,
      omittedCount: 0,
      truncated: false,
    });
    render(<App />);

    await screen.findByRole("button", { name: "选择 晚霞.png" });
    await user.click(screen.getByRole("button", { name: "选择 晚霞.png" }));
    fireEvent.click(screen.getByRole("button", { name: "选择 海边.png" }), { ctrlKey: true });
    await user.click(screen.getByRole("button", { name: "找相似" }));

    const workflow = screen.getByRole("region", { name: "查找与审阅" });
    await within(workflow).findByRole("button", { name: /海边\.png 颜色分 0\.91/ });
    await user.click(screen.getByRole("button", { name: "比较" }));

    expect(await screen.findByRole("heading", { name: "双图 / 四图比较" })).toBeInTheDocument();
    expect(api.fetchPreview).toHaveBeenCalledWith(12, "screen", 1600, 1200);
    expect(api.fetchPreview).toHaveBeenCalledWith(13, "screen", 1600, 1200);
    expect(screen.getByRole("button", { name: "取消选择 晚霞.png" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.getByRole("button", { name: "取消选择 海边.png" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  });

  it("marks the focused review result and restores the multi-selection on back", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, secondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    api.fetchSimilarAssetSearch.mockResolvedValue({
      dimension: "color",
      items: [{ ...secondAsset, similarity: 0.91 }],
      candidateCount: 1,
      omittedCount: 0,
      truncated: false,
    });
    render(<App />);

    await screen.findByRole("button", { name: "选择 晚霞.png" });
    await user.click(screen.getByRole("button", { name: "选择 晚霞.png" }));
    fireEvent.click(screen.getByRole("button", { name: "选择 海边.png" }), { ctrlKey: true });
    await user.click(screen.getByRole("button", { name: "找相似" }));

    const workflow = screen.getByRole("region", { name: "查找与审阅" });
    await within(workflow).findByRole("button", { name: /海边\.png 颜色分 0\.91/ });
    await user.click(screen.getByRole("button", { name: "比较" }));

    const details = screen.getByRole("complementary", { name: "图片详情" });
    await user.click(within(details).getByRole("button", { name: "4 星" }));
    expect(api.updateAssetRating).toHaveBeenCalledWith(13, 4);

    await user.click(screen.getByRole("button", { name: "返回图库" }));
    expect(screen.getByRole("region", { name: "图片网格" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "取消选择 晚霞.png" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.getByRole("button", { name: "取消选择 海边.png" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  });

  it("returns from non-destructive edit without losing the selected asset", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);

    await screen.findByRole("button", { name: "选择 晚霞.png" });
    await user.click(screen.getByRole("button", { name: "选择 晚霞.png" }));
    await user.click(screen.getByRole("button", { name: "编辑副本" }));

    expect(await screen.findByRole("heading", { name: "非破坏性配方" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "图片网格" })).toBeInTheDocument();
    expect(screen.getByRole("complementary", { name: "图片详情" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "返回图库" }));
    expect(screen.getByRole("button", { name: "取消选择 晚霞.png" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  });

  it("restores manual marking on the card without pinning the overlay to selection", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, secondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    render(<App />);

    const firstCard = await screen.findByRole("button", { name: "晚霞.png" });
    const firstShell = firstCard.closest<HTMLElement>(".asset-card-shell");
    const secondCard = screen.getByRole("button", { name: "海边.png" });
    const secondShell = secondCard.closest<HTMLElement>(".asset-card-shell");
    expect(firstShell).not.toBeNull();
    expect(secondShell).not.toBeNull();

    const cardMarks = within(firstShell as HTMLElement);
    expect(cardMarks.getByRole("group", { name: "星级" })).toBeInTheDocument();
    expect(cardMarks.getByRole("group", { name: "色标" })).toBeInTheDocument();
    expect(cardMarks.getByRole("button", { name: "3 星" })).toBeInTheDocument();
    expect(cardMarks.getByRole("button", { name: "红色" })).toBeInTheDocument();

    await user.click(firstCard);
    const details = await screen.findByRole("complementary", { name: "图片详情" });
    expect(within(details).getByRole("group", { name: "星级" })).toBeInTheDocument();
    expect(within(details).getByRole("group", { name: "色标" })).toBeInTheDocument();

    await user.click(cardMarks.getByRole("button", { name: "3 星" }));
    expect(api.updateAssetRating).toHaveBeenCalledWith(asset.id, 3);
    await user.click(cardMarks.getByRole("button", { name: "红色" }));
    expect(api.updateAssetColorLabel).toHaveBeenCalledWith(asset.id, "red");
  });

  it("marks thumbnails with a star badge and a colour-label border in the grid and the filmstrip", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, secondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    render(<App />);

    const firstShell = (
      await screen.findByRole("button", { name: "晚霞.png" })
    ).closest<HTMLElement>(".asset-card-shell") as HTMLElement;
    expect(firstShell.querySelector(".asset-rating-badge")).toBeNull();
    expect(firstShell.className).not.toContain("color-label");

    // The manual-mark filter toolbar no longer offers a clear button.
    const markBar = screen.getByRole("toolbar", { name: "人工标记筛选" });
    expect(within(markBar).queryByRole("button", { name: "清除人工标记筛选" })).toBeNull();

    const details = await screen.findByRole("complementary", { name: "图片详情" });
    await user.click(within(details).getByRole("button", { name: "3 星" }));
    await user.click(within(details).getByRole("button", { name: "红色" }));

    expect(firstShell.querySelector(".asset-rating-badge")?.textContent).toBe("★★★");
    expect(firstShell.className).toContain("color-label-red");

    // The filmstrip keeps its own window of assets, so it has to follow the
    // same marks instead of showing what it was fetched with.
    fireEvent.keyDown(window, { key: "f" });
    const filmstrip = await screen.findByLabelText("胶片栏");
    const tile = within(filmstrip).getByRole("button", { name: "晚霞.png" });
    expect(tile.className).toContain("color-label-red");
    // The star row lives outside the button so it cannot shrink the thumbnail.
    expect(tile.parentElement?.querySelector(".filmstrip-rating-badge")?.textContent).toBe("★★★");
  });

  it("updates the detail panel when another grid image is focused or selected", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, secondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    render(<App />);

    const firstCard = await screen.findByRole("button", { name: "晚霞.png" });
    const secondCard = screen.getByRole("button", { name: "海边.png" });
    await user.click(firstCard);
    const details = screen.getByRole("complementary", { name: "图片详情" });
    expect(within(details).getByRole("heading", { name: "晚霞.png" })).toBeInTheDocument();

    await user.click(secondCard);
    await waitFor(() =>
      expect(within(details).getByRole("heading", { name: "海边.png" })).toBeInTheDocument(),
    );

    await user.click(screen.getByRole("button", { name: "选择 海边.png" }));
    expect(within(details).getByRole("heading", { name: "海边.png" })).toBeInTheDocument();
  });

  it("synchronizes single-preview marks and toggles color shortcuts", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);

    const firstCard = await screen.findByRole("button", { name: "晚霞.png" });
    await user.dblClick(firstCard);
    const details = screen.getByRole("complementary", { name: "图片详情" });

    fireEvent.keyDown(window, { key: "3" });
    await waitFor(() => expect(api.updateAssetRating).toHaveBeenCalledWith(12, 3));
    expect(within(details).getByRole("button", { name: "3 星" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(within(details).getByText("3 星")).toBeInTheDocument();

    // The same rating key again clears the stars, like the star buttons do.
    fireEvent.keyDown(window, { key: "3" });
    await waitFor(() => expect(api.updateAssetRating).toHaveBeenLastCalledWith(12, 0));
    expect(within(details).getByRole("button", { name: "3 星" })).toHaveAttribute(
      "aria-pressed",
      "false",
    );
    expect(within(details).getByText("未评级")).toBeInTheDocument();

    fireEvent.keyDown(window, { key: "6" });
    await waitFor(() => expect(api.updateAssetColorLabel).toHaveBeenCalledWith(12, "red"));
    expect(within(details).getByRole("button", { name: "红色" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );

    fireEvent.keyDown(window, { key: "6" });
    await waitFor(() => expect(api.updateAssetColorLabel).toHaveBeenLastCalledWith(12, null));
    expect(within(details).getByRole("button", { name: "红色" })).toHaveAttribute(
      "aria-pressed",
      "false",
    );
    expect(within(details).getByText("未设置")).toBeInTheDocument();
  });

  it("toggles mark shortcuts for a preview asset that is not in the grid list", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    // The grid only knows one asset, so the preview neighbour is off-list and
    // its marks can only be read from the override / strip / detail sources.
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    api.fetchAssetNeighbor.mockImplementation(
      (_query: unknown, _assetId: number, direction: string) =>
        Promise.resolve(direction === "next" ? secondAsset : null),
    );
    render(<App />);

    const firstCard = await screen.findByRole("button", { name: "晚霞.png" });
    await user.dblClick(firstCard);
    fireEvent.keyDown(window, { key: "ArrowRight" });
    const details = screen.getByRole("complementary", { name: "图片详情" });
    await waitFor(() =>
      expect(
        within(details).getByRole("heading", { name: secondAsset.fileName }),
      ).toBeInTheDocument(),
    );

    fireEvent.keyDown(window, { key: "4" });
    await waitFor(() => expect(api.updateAssetRating).toHaveBeenLastCalledWith(secondAsset.id, 4));
    fireEvent.keyDown(window, { key: "4" });
    await waitFor(() => expect(api.updateAssetRating).toHaveBeenLastCalledWith(secondAsset.id, 0));

    fireEvent.keyDown(window, { key: "6" });
    await waitFor(() =>
      expect(api.updateAssetColorLabel).toHaveBeenLastCalledWith(secondAsset.id, "red"),
    );
    fireEvent.keyDown(window, { key: "6" });
    await waitFor(() =>
      expect(api.updateAssetColorLabel).toHaveBeenLastCalledWith(secondAsset.id, null),
    );
  });

  it("keeps the star filter as one Lightroom-style rating choice", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);

    const manualMarkBar = await screen.findByRole("toolbar", { name: "人工标记筛选" });
    expect(manualMarkBar.closest(".content-toolbar-manual")).not.toBeNull();
    expect(manualMarkBar.closest(".content-toolbar")).not.toBeNull();
    expect(manualMarkBar.closest(".sidebar-filter-area")).toBeNull();
    expect(within(manualMarkBar).queryByText("人工标记筛选")).not.toBeInTheDocument();
    const manualColorGroup = within(manualMarkBar).getByRole("group", { name: "按色标筛选" });
    expect(within(manualColorGroup).getByRole("button", { name: "红色" })).toHaveStyle(
      "background-color: #d66b6b",
    );
    await screen.findByLabelText("图片网格");
    const loadedGridResults = document.querySelector(".grid-workspace-results");
    expect(loadedGridResults).not.toBeNull();
    expect(loadedGridResults).toHaveStyle("--grid-column-count: 6");
    fireEvent.wheel(loadedGridResults as HTMLElement, { ctrlKey: true, deltaY: -100 });
    expect(loadedGridResults).toHaveStyle("--grid-column-count: 4");
    fireEvent.wheel(loadedGridResults as HTMLElement, { ctrlKey: true, deltaY: 100 });
    expect(loadedGridResults).toHaveStyle("--grid-column-count: 6");
    const thirdStar = within(manualMarkBar).getByRole("button", { name: "3 星及以上" });
    const secondStar = within(manualMarkBar).getByRole("button", { name: "2 星及以上" });
    const fourthStar = within(manualMarkBar).getByRole("button", { name: "4 星及以上" });

    await user.click(thirdStar);
    expect(thirdStar).toHaveAttribute("aria-pressed", "true");
    expect(secondStar).toHaveAttribute("aria-pressed", "false");
    expect(fourthStar).toHaveAttribute("aria-pressed", "false");
    expect(thirdStar).toHaveClass("is-active");
    expect(secondStar).toHaveClass("is-active");

    await user.hover(fourthStar);
    expect(thirdStar).toHaveClass("is-active");
    expect(fourthStar).toHaveClass("is-active");
    await user.unhover(fourthStar);

    expect(api.fetchAssets).toHaveBeenLastCalledWith(
      expect.objectContaining({ filter: expect.objectContaining({ ratings: [3] }) }),
    );

    await user.click(screen.getByRole("button", { name: "筛选 1" }));
    const filterDialog = screen.getByRole("dialog", { name: "当前条件" });
    expect(filterDialog).toHaveTextContent("星级");
    expect(filterDialog).toHaveTextContent("3 星及以上");

    await user.click(
      within(filterDialog).getByRole("button", {
        name: "移除筛选条件：星级 3 星及以上",
      }),
    );
    expect(thirdStar).toHaveAttribute("aria-pressed", "false");
  });

  it("keeps the manual mark filter bar available when a filter has no results", async () => {
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [], total: 0, page: 1, pageSize: 200 });
    render(<App />);

    const manualMarkBar = await screen.findByRole("toolbar", { name: "人工标记筛选" });
    expect(manualMarkBar.closest(".content-toolbar-manual")).not.toBeNull();
    expect(await screen.findByText("没有符合条件的图片")).toBeInTheDocument();
    expect(within(manualMarkBar).getByRole("button", { name: "3 星及以上" })).toBeInTheDocument();
  });

  it("summarizes and clears unrated and unlabelled filters independently", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);
    const bar = await screen.findByRole("toolbar", { name: "人工标记筛选" });
    await user.click(within(bar).getByRole("button", { name: "未评级" }));
    await user.click(within(bar).getByRole("button", { name: "无色标" }));
    expect(api.fetchAssets).toHaveBeenLastCalledWith(expect.objectContaining({
      filter: expect.objectContaining({ ratings: [0], ratingComparison: "eq", unlabeledOnly: true }),
    }));
    await user.click(screen.getByRole("button", { name: "筛选 2" }));
    const dialog = screen.getByRole("dialog", { name: "当前条件" });
    await user.click(within(dialog).getByRole("button", { name: "移除筛选条件：星级 未评级" }));
    await user.click(within(dialog).getByRole("button", { name: "移除筛选条件：色标 无色标" }));
    expect(within(bar).getByRole("button", { name: "未评级" })).toHaveAttribute("aria-pressed", "false");
    expect(within(bar).getByRole("button", { name: "无色标" })).toHaveAttribute("aria-pressed", "false");
  });

  it("places analysis status filters above the image results", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([{ ...library, semanticPendingCount: 1 }]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);

    const statusBar = await screen.findByRole("region", { name: "分析状态筛选" });
    expect(statusBar.closest(".center-workspace")).not.toBeNull();
    expect(screen.getByText("更多筛选")).toBeInTheDocument();

    const failedFilter = within(statusBar).getByRole("button", { name: "分析失败" });
    await user.click(failedFilter);
    expect(failedFilter).toHaveAttribute("aria-pressed", "true");
    expect(api.fetchAssets).toHaveBeenLastCalledWith(
      expect.objectContaining({
        filter: expect.objectContaining({ analysisStatus: "failed" }),
      }),
    );
  });

  it("renders an explicit source-derived library tree without folder navigation", async () => {
    const childLibrary: LibrarySummary = {
      ...library,
      id: 8,
      name: "子图库",
      rootPath: "C:\\fixtures\\中文 图库\\子图库",
      sourcePath: "C:\\fixtures\\中文 图库\\子图库",
      sourceIdentityKey: "c:/fixtures/中文 图库/子图库",
      parentLibraryId: library.id,
      presentCount: 1,
      assetCount: 1,
    };
    api.fetchLibraries.mockResolvedValue([library, childLibrary]);
    render(<App />);

    expect(screen.queryByText("原始文件夹")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "折叠左侧面板" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "折叠右侧面板" })).not.toBeInTheDocument();
    expect(document.querySelector(".panel-toggle")).toBeNull();
    const importButton = screen.getByRole("button", { name: "添加图库或收藏夹" });
    expect(importButton).toBeInTheDocument();
    expect(importButton.closest(".panel-titlebar")).not.toBeNull();
    expect(document.querySelector(".library-area-heading")).toBeNull();
    expect(await screen.findByText("子图库")).toBeInTheDocument();
  });

  it("collapses and expands child libraries from the tree arrow", async () => {
    const user = userEvent.setup();
    const childLibrary: LibrarySummary = {
      ...library,
      id: 8,
      name: "子图库",
      rootPath: "C:\\fixtures\\中文 图库\\子图库",
      sourcePath: "C:\\fixtures\\中文 图库\\子图库",
      sourceIdentityKey: "c:/fixtures/中文 图库/子图库",
      parentLibraryId: library.id,
      presentCount: 1,
      assetCount: 1,
    };
    api.fetchLibraries.mockResolvedValue([library, childLibrary]);
    render(<App />);

    expect(await screen.findByText("子图库")).toBeInTheDocument();
    const collapseButton = screen.getByRole("button", { name: `折叠 ${library.name}` });
    expect(collapseButton).toHaveAttribute("aria-expanded", "true");
    await user.click(collapseButton);

    expect(screen.queryByText("子图库")).not.toBeInTheDocument();
    const expandButton = screen.getByRole("button", { name: `展开 ${library.name}` });
    expect(expandButton).toHaveAttribute("aria-expanded", "false");
    await user.click(expandButton);

    expect(await screen.findByText("子图库")).toBeInTheDocument();
  });

  it("updates scan progress and sends cancellation", async () => {
    const user = userEvent.setup();
    api.chooseLibraryFolder.mockResolvedValue("C:\\fixtures\\scan");
    render(<App />);
    await screen.findByRole("heading", { name: "建立本地图片库" });
    await user.click(screen.getAllByRole("button", { name: "选择照片文件夹" })[0]);

    act(() => {
      progressListener?.({
        taskId: "task-1",
        libraryId: 7,
        status: "running",
        stage: "processing",
        discovered: 20,
        processed: 4,
        succeeded: 3,
        failed: 1,
        skipped: 2,
        missing: 0,
        currentPath: "C:\\fixtures\\scan\\four.png",
        error: null,
      });
    });

    const taskTrigger = await screen.findByRole("button", { name: "查看后台任务" });
    expect(taskTrigger).toHaveAttribute("aria-expanded", "false");
    await user.click(taskTrigger);
    expect(taskTrigger).toHaveAttribute("aria-expanded", "true");
    expect(await screen.findByText("发现 20")).toBeInTheDocument();
    expect(screen.getByText("失败 1")).toBeInTheDocument();
    expect(screen.queryByText("Timing (cumulative)")).not.toBeInTheDocument();
    const scanPanel = document.querySelector(".scan-panel");
    expect(scanPanel?.closest(".task-status-popover")).not.toBeNull();
    expect(scanPanel?.closest(".center-column")).toBeNull();
    expect(screen.getByRole("progressbar", { name: "扫描进度" })).toHaveAttribute(
      "aria-valuenow",
      "20",
    );
    await user.click(screen.getByRole("button", { name: "取消扫描" }));
    expect(api.cancelLibraryScan).toHaveBeenCalledWith("task-1");
  });

  it("retains completed scan counts until dismissed and keeps later scans visible", async () => {
    const user = userEvent.setup();
    api.chooseLibraryFolder.mockResolvedValue("C:\\fixtures\\scan");
    render(<App />);
    await screen.findByRole("heading", { name: "建立本地图片库" });
    await waitFor(() => expect(progressListener).toBeDefined());

    act(() => {
      progressListener?.({
        taskId: "task-1",
        libraryId: 7,
        status: "running",
        stage: "processing",
        discovered: 3,
        processed: 2,
        succeeded: 2,
        failed: 0,
        skipped: 0,
        missing: 0,
        currentPath: null,
        error: null,
      });
    });

    const trigger = await screen.findByRole("button", { name: "查看后台任务" });
    await user.click(trigger);
    vi.useFakeTimers();
    try {
      act(() => {
        progressListener?.({
          taskId: "task-1",
          libraryId: 7,
          status: "completed",
          stage: "completed",
          discovered: 3,
          processed: 3,
          succeeded: 3,
          failed: 0,
          skipped: 0,
          missing: 0,
          currentPath: null,
          error: null,
          performance: {
            discoveryUs: 1_000,
            ownershipLookupUs: 1_000,
            metadataLookupUs: 2_000,
            fingerprintUs: 3_000,
            imageProcessingUs: 4_000,
            exifUs: 0,
            sourceDimensionUs: 0,
            decodeUs: 2_000,
            sourceDecodeUs: 0,
            thumbnailDecodeUs: 2_000,
            resizeUs: 0,
            featureAnalysisUs: 1_000,
            thumbnailWriteUs: 0,
            databaseWriteUs: 1_000,
            coldFiles: 2,
            reanalyzedFiles: 1,
            processedFiles: 3,
            skippedFiles: 0,
            failedFiles: 0,
          },
        });
      });
      act(() => vi.advanceTimersByTime(1_000));

      expect(screen.getByRole("button", { name: "查看后台任务" })).toBeInTheDocument();
      expect(screen.queryByRole("group", { name: "扫描性能诊断" })).not.toBeInTheDocument();
      expect(screen.queryByText("Timing (cumulative)")).not.toBeInTheDocument();
      const processingCounts = screen.getByRole("group", { name: "扫描处理计数" });
      expect(within(processingCounts).getByText("新文件已判定需处理")).toBeInTheDocument();
      expect(within(processingCounts).getByText("2 张")).toBeInTheDocument();
      expect(within(processingCounts).getByText("已有文件需重分析")).toBeInTheDocument();
      expect(within(processingCounts).getByText("1 张")).toBeInTheDocument();
      expect(within(processingCounts).getByText("已有文件跳过")).toBeInTheDocument();
      const dismissButton = screen.getByRole("button", { name: "关闭扫描状态" });
      expect(dismissButton).toHaveAttribute("title", "关闭扫描状态");
      fireEvent.click(dismissButton);
      expect(screen.queryByRole("button", { name: "查看后台任务" })).not.toBeInTheDocument();

      act(() => {
        progressListener?.({
          taskId: "task-2",
          libraryId: 7,
          status: "running",
          stage: "processing",
          discovered: 4,
          processed: 1,
          succeeded: 1,
          failed: 0,
          skipped: 0,
          missing: 0,
          currentPath: null,
          error: null,
        });
      });
      const nextTrigger = screen.getByRole("button", { name: "查看后台任务" });
      expect(nextTrigger).toHaveTextContent("导入中");
      fireEvent.click(nextTrigger);
      expect(screen.getByText("发现 4")).toBeInTheDocument();

      act(() => {
        progressListener?.({
          taskId: "task-2",
          libraryId: 7,
          status: "completed",
          stage: "completed",
          discovered: 4,
          processed: 4,
          succeeded: 4,
          failed: 0,
          skipped: 0,
          missing: 0,
          currentPath: null,
          error: null,
        });
      });
      act(() => {
        progressListener?.({
          taskId: "task-3",
          libraryId: 7,
          status: "running",
          stage: "processing",
          discovered: 5,
          processed: 2,
          succeeded: 2,
          failed: 0,
          skipped: 0,
          missing: 0,
          currentPath: null,
          error: null,
        });
      });

      expect(screen.getByRole("button", { name: "查看后台任务" })).toHaveTextContent("导入中");
      expect(screen.queryByText("发现 4")).not.toBeInTheDocument();
      fireEvent.click(screen.getByRole("button", { name: "查看后台任务" }));
      expect(screen.getByText("发现 5")).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it("resets scan cancellation when the backend declines the request", async () => {
    const user = userEvent.setup();
    api.chooseLibraryFolder.mockResolvedValue("C:\\fixtures\\scan");
    api.cancelLibraryScan.mockResolvedValueOnce({ taskId: "task-1", accepted: false });
    render(<App />);
    await screen.findByRole("heading", { name: "建立本地图片库" });

    act(() => {
      progressListener?.({
        taskId: "task-1",
        libraryId: 7,
        status: "running",
        stage: "processing",
        discovered: 2,
        processed: 1,
        succeeded: 1,
        failed: 0,
        skipped: 0,
        missing: 0,
        currentPath: "C:\\fixtures\\scan\\one.png",
        error: null,
      });
    });

    await user.click(await screen.findByRole("button", { name: "查看后台任务" }));
    await user.click(screen.getByRole("button", { name: "取消扫描" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "取消扫描" })).toBeEnabled());
    expect(screen.getByRole("alert")).toHaveTextContent("扫描任务已经结束，无法再次取消。");
  });

  it("serializes semantic controls and ignores a late response after terminal progress", async () => {
    const user = userEvent.setup();
    render(<App />);
    await waitFor(() => expect(semanticProgressListener).toBeDefined());

    const runningProgress: SemanticProgress = {
      jobId: "semantic-1",
      libraryId: 7,
      status: "running",
      total: 2,
      processed: 0,
      completed: 0,
      failed: 0,
      skipped: 0,
      currentAssetId: null,
      currentPath: null,
      executionBackend: "cpu",
      modelName: "SigLIP2",
      modelVersion: "test",
      error: null,
    };
    act(() => {
      semanticProgressListener?.(runningProgress);
    });

    const taskTrigger = await screen.findByRole("button", { name: "查看后台任务" });
    await user.click(taskTrigger);
    let resolvePause: ((value: { jobId: string; accepted: boolean }) => void) | undefined;
    api.pauseSemanticAnalysis.mockImplementationOnce(
      () =>
        new Promise<{ jobId: string; accepted: boolean }>((resolve) => {
          resolvePause = resolve;
        }),
    );

    const pauseButton = screen.getByRole("button", { name: "暂停" });
    await user.click(pauseButton);
    expect(api.pauseSemanticAnalysis).toHaveBeenCalledOnce();
    expect(pauseButton).toBeDisabled();
    await user.click(pauseButton);
    expect(api.pauseSemanticAnalysis).toHaveBeenCalledOnce();

    act(() => {
      semanticProgressListener?.({
        ...runningProgress,
        status: "completed",
        processed: 2,
        completed: 2,
      });
    });
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: "查看后台任务" })).not.toBeInTheDocument(),
    );

    expect(resolvePause).toBeDefined();
    await act(async () => {
      resolvePause?.({ jobId: "semantic-1", accepted: true });
      await Promise.resolve();
    });
    expect(screen.queryByRole("button", { name: "查看后台任务" })).not.toBeInTheDocument();
  });

  it("keeps an accepted pause when an older semantic fetch returns running", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    let resolveStaleFetch: ((progress: SemanticProgress | null) => void) | undefined;
    api.fetchSemanticProgress.mockResolvedValueOnce(null).mockImplementationOnce(
      () =>
        new Promise<SemanticProgress | null>((resolve) => {
          resolveStaleFetch = resolve;
        }),
    );
    render(<App />);
    await waitFor(() => expect(api.fetchSemanticProgress).toHaveBeenCalledTimes(1));
    await waitFor(() => {
      expect(progressListener).toBeDefined();
      expect(semanticProgressListener).toBeDefined();
    });

    const runningProgress: SemanticProgress = {
      jobId: "semantic-1",
      libraryId: 7,
      status: "running",
      total: 2,
      processed: 0,
      completed: 0,
      failed: 0,
      skipped: 0,
      currentAssetId: null,
      currentPath: null,
      executionBackend: "cpu",
      modelName: "SigLIP2",
      modelVersion: "test",
      error: null,
    };
    act(() => {
      semanticProgressListener?.(runningProgress);
    });

    act(() => {
      progressListener?.({
        taskId: "task-refresh",
        libraryId: 7,
        status: "completed",
        stage: "completed",
        discovered: 0,
        processed: 0,
        succeeded: 0,
        failed: 0,
        skipped: 0,
        missing: 0,
        currentPath: null,
        error: null,
      });
    });
    await waitFor(() => expect(api.fetchSemanticProgress).toHaveBeenCalledTimes(2));
    expect(resolveStaleFetch).toBeDefined();

    await user.click(await screen.findByRole("button", { name: "查看后台任务" }));
    api.pauseSemanticAnalysis.mockResolvedValueOnce({ jobId: "semantic-1", accepted: true });
    await user.click(screen.getByRole("button", { name: "暂停" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "继续" })).toBeInTheDocument());

    await act(async () => {
      resolveStaleFetch?.(runningProgress);
      await Promise.resolve();
    });
    expect(screen.getByRole("button", { name: "继续" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "暂停" })).not.toBeInTheDocument();
  });

  it("moves a library to the root through drag and drop", async () => {
    const childLibrary: LibrarySummary = {
      ...library,
      id: 8,
      name: "子图库",
      rootPath: "C:\\fixtures\\中文 图库\\子图库",
      sourcePath: "C:\\fixtures\\中文 图库\\子图库",
      sourceIdentityKey: "c:/fixtures/中文 图库/子图库",
      parentLibraryId: library.id,
    };
    api.fetchLibraries.mockResolvedValue([library, childLibrary]);
    render(<App />);
    await screen.findByText("子图库");

    const sourceButton = screen.getByTitle(childLibrary.sourcePath);
    const rootDropTarget = screen.getByText("拖到这里移出当前父图库");
    fireEvent.pointerDown(sourceButton, { button: 0, pointerId: 1, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(rootDropTarget, { pointerId: 1, clientX: 30, clientY: 30 });
    expect(sourceButton.closest(".library-tree-row")).toHaveClass("is-dragging");
    expect(rootDropTarget).toHaveClass("library-root-drop-target");
    fireEvent.pointerUp(rootDropTarget, { pointerId: 1, clientX: 30, clientY: 30 });

    await waitFor(() => expect(api.setLibraryParent).toHaveBeenCalledWith(8, null));
  });

  it("moves a top-level library onto another library", async () => {
    const targetLibrary: LibrarySummary = {
      ...library,
      id: 9,
      name: "另一个图库",
      rootPath: "D:\\fixtures\\另一个图库",
      sourcePath: "D:\\fixtures\\另一个图库",
      sourceIdentityKey: "d:/fixtures/另一个图库",
      parentLibraryId: null,
    };
    api.fetchLibraries.mockResolvedValue([library, targetLibrary]);
    render(<App />);
    await screen.findByTitle(targetLibrary.sourcePath);

    const sidebar = screen.getByRole("complementary", { name: "图库与筛选" });
    const libraryButtonBySourcePath = (sourcePath: string) =>
      Array.from(sidebar.querySelectorAll<HTMLButtonElement>("button[title]")).find(
        (button) => button.title === sourcePath,
      );
    const sourceButton = libraryButtonBySourcePath(library.sourcePath);
    const targetButton = libraryButtonBySourcePath(targetLibrary.sourcePath);
    expect(sourceButton).toBeDefined();
    expect(targetButton).toBeDefined();
    const targetRow = targetButton?.closest(".library-tree-row");
    expect(targetRow).not.toBeNull();
    fireEvent.pointerDown(sourceButton as HTMLElement, {
      button: 0,
      pointerId: 2,
      clientX: 10,
      clientY: 10,
    });
    await act(async () => {
      fireEvent.pointerMove(targetRow as HTMLElement, {
        pointerId: 2,
        clientX: 30,
        clientY: 30,
      });
    });
    expect(sourceButton?.closest(".library-tree-row")).toHaveClass("is-dragging");
    await waitFor(() => expect(targetRow).toHaveClass("is-drag-over"));
    fireEvent.pointerUp(targetRow as HTMLElement, {
      pointerId: 2,
      clientX: 30,
      clientY: 30,
    });

    await waitFor(() => expect(api.setLibraryParent).toHaveBeenCalledWith(7, 9));
  });

  it("moves an asset to another library without moving the source file", async () => {
    const targetLibrary: LibrarySummary = {
      ...library,
      id: 9,
      name: "另一个图库",
      rootPath: "D:\\fixtures\\另一个图库",
      sourcePath: "D:\\fixtures\\另一个图库",
      sourceIdentityKey: "d:/fixtures/另一个图库",
      parentLibraryId: null,
    };
    api.fetchLibraries.mockResolvedValue([library, targetLibrary]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);

    const assetCard = await screen.findByRole("button", { name: asset.fileName });
    const sidebar = screen.getByRole("complementary", { name: "图库与筛选" });
    const targetButton = Array.from(
      sidebar.querySelectorAll<HTMLButtonElement>("button[title]"),
    ).find((button) => button.title === targetLibrary.sourcePath);
    const targetRow = targetButton?.closest(".library-tree-row");
    expect(targetRow).not.toBeNull();

    fireEvent.pointerDown(assetCard, {
      button: 0,
      pointerId: 3,
      clientX: 10,
      clientY: 10,
    });
    fireEvent.pointerMove(targetRow as HTMLElement, {
      pointerId: 3,
      clientX: 30,
      clientY: 30,
    });
    expect(targetRow).toHaveClass("is-asset-drag-over");
    fireEvent.pointerUp(targetRow as HTMLElement, {
      pointerId: 3,
      clientX: 30,
      clientY: 30,
    });

    await waitFor(() => expect(api.assignAssetToLibrary).toHaveBeenCalledWith(12, 9));
    expect(asset.absolutePath).toBe("C:\\fixtures\\中文 图库\\晚霞.png");
  });

  it("moves all selected assets to another library", async () => {
    const targetLibrary: LibrarySummary = {
      ...library,
      id: 9,
      name: "另一个图库",
      rootPath: "D:\\fixtures\\另一个图库",
      sourcePath: "D:\\fixtures\\另一个图库",
      sourceIdentityKey: "d:/fixtures/另一个图库",
      parentLibraryId: null,
    };
    api.fetchLibraries.mockResolvedValue([library, targetLibrary]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, secondAsset, thirdAsset],
      total: 3,
      page: 1,
      pageSize: 200,
    });
    render(<App />);

    const firstCheck = await screen.findByRole("button", { name: "选择 晚霞.png" });
    const thirdCheck = screen.getByRole("button", { name: "选择 山谷.png" });
    fireEvent.click(firstCheck);
    fireEvent.click(thirdCheck, { shiftKey: true });
    expect(await screen.findByText("已选择 3 张")).toBeInTheDocument();

    const secondCard = screen.getByRole("button", { name: "海边.png" });
    const targetButton = Array.from(
      screen
        .getByRole("complementary", { name: "图库与筛选" })
        .querySelectorAll<HTMLButtonElement>("button[title]"),
    ).find((button) => button.title === targetLibrary.sourcePath);
    const targetRow = targetButton?.closest(".library-tree-row");
    expect(targetRow).not.toBeNull();

    fireEvent.pointerDown(secondCard, {
      button: 0,
      pointerId: 4,
      clientX: 10,
      clientY: 10,
    });
    fireEvent.pointerMove(targetRow as HTMLElement, {
      pointerId: 4,
      clientX: 30,
      clientY: 30,
    });
    fireEvent.pointerUp(targetRow as HTMLElement, {
      pointerId: 4,
      clientX: 30,
      clientY: 30,
    });

    await waitFor(() => {
      expect(api.assignAssetToLibrary).toHaveBeenNthCalledWith(1, 12, 9);
      expect(api.assignAssetToLibrary).toHaveBeenNthCalledWith(2, 13, 9);
      expect(api.assignAssetToLibrary).toHaveBeenNthCalledWith(3, 14, 9);
    });
  });

  it("keeps a fully successful scan visible until the status is dismissed", async () => {
    const user = userEvent.setup();
    api.chooseLibraryFolder.mockResolvedValue("C:\\fixtures\\successful-scan");
    render(<App />);
    await screen.findByRole("heading", { name: "建立本地图片库" });
    await user.click(screen.getAllByRole("button", { name: "选择照片文件夹" })[0]);

    act(() => {
      progressListener?.({
        taskId: "task-1",
        libraryId: 7,
        status: "completed",
        stage: "completed",
        discovered: 3,
        processed: 3,
        succeeded: 3,
        failed: 0,
        skipped: 0,
        missing: 0,
        currentPath: null,
        error: null,
      });
    });

    const taskTrigger = await screen.findByRole("button", { name: "查看后台任务" });
    await user.click(taskTrigger);
    expect(screen.getByRole("progressbar", { name: "扫描进度" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "关闭扫描状态" }));
    expect(screen.queryByRole("progressbar", { name: "扫描进度" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "查看后台任务" })).not.toBeInTheDocument();
  });

  it("requests a new stable sort when the user changes the sort field", async () => {
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);
    await screen.findByRole("button", { name: "晚霞.png" });

    fireEvent.change(screen.getByLabelText("排序"), { target: { value: "brightness" } });

    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({ libraryId: 7, sort: "brightness", direction: "desc" }),
      ),
    );
  });

  it("updates gallery context with sorting and lets a capture filter take priority", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 120 });
    api.fetchCaptureMetadataOptions.mockResolvedValue([
      { value: "FUJIFILM X-T5", label: "FUJIFILM X-T5", assetCount: 1 },
    ]);
    render(<App />);
    await screen.findByRole("button", { name: asset.fileName });

    const getContextValue = () => document.querySelector<HTMLElement>(".asset-context-value");
    expect(getContextValue()).toHaveTextContent("2026/08/05");

    fireEvent.change(screen.getByLabelText("排序"), { target: { value: "brightness" } });
    await waitFor(() => expect(getContextValue()).toHaveTextContent("64%"));

    fireEvent.change(screen.getByLabelText("排序"), { target: { value: "file_name" } });
    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({ sort: "file_name" }),
      ),
    );
    await waitFor(() => expect(getContextValue()).not.toBeInTheDocument());

    const sidebar = screen.getByRole("complementary", { name: "图库与筛选" });
    const capturePanel = (await within(sidebar).findByText("拍摄参数")).closest(".panel-section");
    await user.click(within(capturePanel as HTMLElement).getByRole("button", { name: /相机/ }));
    await user.click(await screen.findByRole("button", { name: /FUJIFILM X-T5/ }));

    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({
          sort: "file_name",
          filter: expect.objectContaining({
            captureMetadata: expect.objectContaining({ camera: ["FUJIFILM X-T5"] }),
          }),
        }),
      ),
    );
    expect(getContextValue()).toHaveTextContent("FUJIFILM X-T5");
    expect(getContextValue()).toHaveAttribute("title", "相机：FUJIFILM X-T5");
  });

  it("keeps selected assets and filters while sorting by a chosen color", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, secondAsset],
      total: 2,
      page: 1,
      pageSize: 120,
    });
    render(<App />);
    await screen.findByRole("button", { name: asset.fileName });

    fireEvent.change(screen.getByLabelText("搜索图片"), { target: { value: "晚霞" } });
    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({ filter: expect.objectContaining({ search: "晚霞" }) }),
      ),
    );
    await user.click(screen.getByRole("button", { name: `选择 ${asset.fileName}` }));
    expect(await screen.findByText("已选择 1 张")).toBeInTheDocument();

    fireEvent.change(screen.getByLabelText("排序"), { target: { value: "color_area" } });
    const sortColor = await screen.findByLabelText("排序颜色");
    expect(sortColor).toHaveValue("red");
    expect(screen.getByRole("button", { name: `取消选择 ${asset.fileName}` })).toHaveAttribute(
      "aria-pressed",
      "true",
    );

    fireEvent.change(sortColor, { target: { value: "blue" } });
    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({
          sort: "color_area",
          sortColor: "blue",
          page: 1,
          filter: expect.objectContaining({ search: "晚霞" }),
        }),
      ),
    );
    expect(screen.getByRole("button", { name: `取消选择 ${asset.fileName}` })).toHaveAttribute(
      "aria-pressed",
      "true",
    );

    fireEvent.change(screen.getByLabelText("排序"), { target: { value: "modified_time" } });
    expect(screen.queryByLabelText("排序颜色")).not.toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("排序"), { target: { value: "color_saturation" } });
    expect(screen.getByLabelText("排序颜色")).toHaveValue("blue");
    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({ sort: "color_saturation", sortColor: "blue" }),
      ),
    );
    expect(screen.getByRole("button", { name: `取消选择 ${asset.fileName}` })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  });

  it("ignores a preview neighbor returned for the previous color sort", async () => {
    const pendingNeighbors: Array<{
      sort: string;
      sortColor?: string;
      resolve: (value: AssetListItem | null) => void;
    }> = [];
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockImplementation((query: { sort: string }) =>
      Promise.resolve({
        items: query.sort === "color_area" ? [secondAsset] : [asset, secondAsset],
        total: 2,
        page: 1,
        pageSize: 120,
      }),
    );
    api.fetchAssetMembership.mockImplementation((_query: unknown, assetId: number) =>
      Promise.resolve(assetId === asset.id ? asset : null),
    );
    api.fetchAssetNeighbor.mockImplementation(
      (query: { sort: string; sortColor?: string }) =>
        new Promise((resolve) => {
          pendingNeighbors.push({ sort: query.sort, sortColor: query.sortColor, resolve });
        }),
    );
    render(<App />);

    await userEvent.click(await screen.findByRole("button", { name: asset.fileName }));
    await userEvent.click(screen.getByRole("button", { name: "单图预览" }));
    fireEvent.change(screen.getByLabelText("排序"), { target: { value: "color_area" } });
    await waitFor(() =>
      expect(api.fetchAssetMembership).toHaveBeenCalledWith(
        expect.objectContaining({ sort: "color_area", sortColor: "red" }),
        asset.id,
      ),
    );
    await waitFor(() => expect(screen.getByAltText(asset.fileName)).toBeInTheDocument());

    fireEvent.keyDown(window, { key: "ArrowRight" });
    await waitFor(() =>
      expect(
        pendingNeighbors.some(
          (neighbor) => neighbor.sort === "color_area" && neighbor.sortColor === "red",
        ),
      ).toBe(true),
    );
    expect(api.fetchAssetNeighbor).toHaveBeenCalledWith(
      expect.objectContaining({ sort: "color_area", sortColor: "red" }),
      asset.id,
      "next",
    );

    fireEvent.change(screen.getByLabelText("排序颜色"), { target: { value: "blue" } });
    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({ sort: "color_area", sortColor: "blue" }),
      ),
    );
    await waitFor(() => expect(screen.getByAltText(asset.fileName)).toBeInTheDocument());
    await act(async () => {
      pendingNeighbors
        .filter((neighbor) => neighbor.sort === "color_area" && neighbor.sortColor === "red")
        .forEach((neighbor) => neighbor.resolve(thirdAsset));
    });

    expect(screen.getByAltText(asset.fileName)).toBeInTheDocument();
    expect(screen.queryByAltText(thirdAsset.fileName)).not.toBeInTheDocument();
  });

  it("debounces text search and ignores a result invalidated by the next edit", async () => {
    const staleResultAsset = { ...asset, id: 991, fileName: "过时结果.png" };
    let resolveStaleSearch:
      | ((result: {
          items: AssetListItem[];
          total: number;
          page: number;
          pageSize: number;
        }) => void)
      | null = null;
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockImplementation((query: { filter: { search: string | null } }) => {
      if (query.filter.search === "晚霞") {
        return new Promise((resolve) => {
          resolveStaleSearch = resolve;
        });
      }
      if (query.filter.search === "海边") {
        return Promise.resolve({ items: [secondAsset], total: 1, page: 1, pageSize: 120 });
      }
      return Promise.resolve({ items: [asset], total: 1, page: 1, pageSize: 120 });
    });
    render(<App />);
    expect(await screen.findByRole("button", { name: "晚霞.png" })).toBeInTheDocument();

    vi.useFakeTimers();
    const searchInput = screen.getByRole("textbox", { name: "搜索图片" });
    fireEvent.change(searchInput, { target: { value: "晚霞" } });
    act(() => vi.advanceTimersByTime(249));
    expect(api.fetchAssets).toHaveBeenCalledTimes(1);
    act(() => vi.advanceTimersByTime(1));
    expect(api.fetchAssets).toHaveBeenCalledTimes(2);
    expect(api.fetchAssets).toHaveBeenLastCalledWith(
      expect.objectContaining({ filter: expect.objectContaining({ search: "晚霞" }) }),
    );

    fireEvent.change(searchInput, { target: { value: "海边" } });
    if (!resolveStaleSearch) throw new Error("the stale search request did not start");
    await act(async () => {
      resolveStaleSearch?.({ items: [staleResultAsset], total: 1, page: 1, pageSize: 120 });
      await Promise.resolve();
    });
    expect(screen.queryByRole("button", { name: "过时结果.png" })).not.toBeInTheDocument();

    await act(async () => {
      vi.advanceTimersByTime(250);
      await Promise.resolve();
    });
    expect(api.fetchAssets).toHaveBeenCalledTimes(3);
    expect(api.fetchAssets).toHaveBeenLastCalledWith(
      expect.objectContaining({ filter: expect.objectContaining({ search: "海边" }) }),
    );
    vi.useRealTimers();
    expect(await screen.findByRole("button", { name: "海边.png" })).toBeInTheDocument();
  });

  it("loads grid results continuously without gallery pagination", async () => {
    const user = userEvent.setup();
    const firstPageAssets = Array.from({ length: 120 }, (_, index) =>
      index === 0
        ? asset
        : {
            ...asset,
            id: 50_000 + index,
            fileName: `页面一-${index}.jpg`,
            relativePath: `页面一-${index}.jpg`,
            absolutePath: `C:\\fixtures\\中文 图库\\页面一-${index}.jpg`,
          },
    );
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockImplementation((query: { page: number }) =>
      Promise.resolve(
        query.page === 1
          ? { items: firstPageAssets, total: 121, page: 1, pageSize: 120 }
          : { items: [secondAsset], total: 121, page: 2, pageSize: 120 },
      ),
    );
    render(<App />);

    expect(await screen.findByRole("button", { name: "晚霞.png" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "选择 晚霞.png" }));
    expect(await screen.findByText("已选择 1 张")).toBeInTheDocument();
    expect(api.fetchAssets).toHaveBeenCalledWith(
      expect.objectContaining({ page: 1, pageSize: 120 }),
    );
    const results = document.querySelector<HTMLElement>(".grid-workspace-results");
    expect(results).not.toBeNull();
    if (!results) throw new Error("grid results are missing");
    const grid = document.querySelector<HTMLElement>(".virtual-asset-grid");
    expect(grid).not.toBeNull();
    if (!grid) throw new Error("virtual grid is missing");
    Object.defineProperties(results, {
      clientHeight: { configurable: true, value: 720 },
      clientWidth: { configurable: true, value: 1_000 },
      scrollHeight: {
        configurable: true,
        get: () => Number.parseFloat(grid.style.height),
      },
      scrollTop: { configurable: true, writable: true, value: 0 },
    });
    await act(async () => {
      fireEvent.resize(window);
      await new Promise((resolve) => window.setTimeout(resolve, 40));
    });
    results.scrollTop = results.scrollHeight - results.clientHeight;
    await act(async () => {
      fireEvent.scroll(results);
      await new Promise((resolve) => window.setTimeout(resolve, 40));
    });
    expect(await screen.findByRole("button", { name: "海边.png" })).toBeInTheDocument();
    expect(screen.getByText("已选择 1 张")).toBeInTheDocument();
    expect(screen.queryByRole("navigation", { name: "图库分页" })).not.toBeInTheDocument();
    expect(api.fetchAssets).toHaveBeenCalledWith(expect.objectContaining({ page: 2 }));
  });

  it("preserves hidden selections across filters and requires explicit inclusion for actions", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset, secondAsset], total: 2, page: 1, pageSize: 200 });
    api.fetchMatchingAssetIds.mockImplementation(async (query: { filter: { search: string } }) =>
      query.filter.search ? [secondAsset.id] : [asset.id, secondAsset.id],
    );
    render(<App />);
    const card = await screen.findByRole("button", { name: asset.fileName });
    fireEvent.keyDown(card, { key: " " });
    await screen.findByText("已选择 1 张");
    fireEvent.change(screen.getByLabelText("搜索图片"), { target: { value: "海边" } });
    await screen.findByText("当前可见 0 张 · 隐藏 1 张");
    expect(screen.getByRole("button", { name: "批量修正" })).toBeDisabled();
    await user.click(screen.getByRole("checkbox", { name: "包含隐藏项" }));
    expect(screen.getByRole("button", { name: "批量修正" })).toBeEnabled();
    fireEvent.change(screen.getByLabelText("搜索图片"), { target: { value: "" } });
    await waitFor(() => expect(screen.queryByRole("checkbox", { name: "包含隐藏项" })).not.toBeInTheDocument());
    fireEvent.change(screen.getByLabelText("搜索图片"), { target: { value: "海边" } });
    await screen.findByText("当前可见 0 张 · 隐藏 1 张");
    expect(screen.getByRole("checkbox", { name: "包含隐藏项" })).not.toBeChecked();
    await user.click(screen.getByRole("button", { name: "清除选择" }));
    expect(screen.queryByText("已选择 1 张")).not.toBeInTheDocument();
  });
  it("selects every asset matching the current query across API pages", async () => {
    const user = userEvent.setup();
    const matches = Array.from({ length: 501 }, (_, index) => ({
      ...asset,
      id: 1_000 + index,
      fileName: `匹配-${index}.png`,
      absolutePath: `C:\\fixtures\\中文 图库\\匹配-${index}.png`,
      relativePath: `匹配-${index}.png`,
    }));
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockImplementation((query: { page: number; pageSize: number }) => {
      if (query.pageSize === 500) {
        const start = (query.page - 1) * query.pageSize;
        return Promise.resolve({
          items: matches.slice(start, start + query.pageSize),
          total: matches.length,
          page: query.page,
          pageSize: query.pageSize,
        });
      }
      return Promise.resolve({ items: [asset], total: matches.length, page: 1, pageSize: 120 });
    });
    render(<App />);

    expect(await screen.findByText("全部匹配 501 张")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "选择全部匹配" }));

    expect(await screen.findByText("已选择 501 张")).toBeInTheDocument();
    expect(api.fetchAssets).toHaveBeenCalledWith(
      expect.objectContaining({ page: 1, pageSize: 500 }),
    );
    expect(api.fetchAssets).toHaveBeenCalledWith(
      expect.objectContaining({ page: 2, pageSize: 500 }),
    );
  });

  it("locates an asset opened from Favorites back in its source library", async () => {
    const user = userEvent.setup();
    const favoriteNode = {
      kind: "collection" as const,
      collection: {
        id: 100,
        name: "默认收藏",
        description: "",
        createdAt: "2026-08-06T10:00:00Z",
        updatedAt: "2026-08-06T10:00:00Z",
        assetCount: 1,
        parentCollectionId: null,
        collectionKind: "system_favorites" as const,
        systemKey: "default_favorites",
        displayOrder: -1,
      },
      children: [],
    };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchBrowseNodes.mockResolvedValue([favoriteNode]);
    api.fetchAssetPosition.mockResolvedValue(1);
    api.fetchAssets.mockImplementation((query: { libraryId: number | null }) =>
      Promise.resolve(
        query.libraryId === library.id
          ? { items: [asset, secondAsset], total: 2, page: 1, pageSize: 200 }
          : { items: [asset], total: 1, page: 1, pageSize: 200 },
      ),
    );
    render(<App />);

    await screen.findByRole("button", { name: asset.fileName });
    const favoritesButton = sidebarButtonWithTitle("默认收藏");
    if (!favoritesButton) throw new Error("the Favorites source is missing from the sidebar");
    await user.click(favoritesButton);
    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({
          filter: expect.objectContaining({ favoriteOnly: true, collectionId: null }),
        }),
      ),
    );

    await user.click(await screen.findByRole("button", { name: asset.fileName }));
    const locateButton = screen.getByRole("button", { name: "定位图库" });
    await waitFor(() => expect(locateButton).toBeEnabled());
    await user.click(locateButton);

    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({
          libraryId: library.id,
          filter: expect.objectContaining({
            favoriteOnly: false,
            collectionId: null,
            search: null,
          }),
        }),
      ),
    );
    expect(api.fetchAssetPosition).toHaveBeenCalledWith(expect.anything(), asset.id);
    expect(
      await screen.findByText(`已定位：${library.name} / ${asset.relativePath}`),
    ).toBeInTheDocument();
    await waitFor(() =>
      expect(sidebarButtonWithTitle(library.sourcePath)).toHaveClass("is-active"),
    );
  });

  it("keeps the active filter when locating and flags filtered-out photos", async () => {
    const user = userEvent.setup();
    const favoriteNode = {
      kind: "collection" as const,
      collection: {
        id: 100,
        name: "默认收藏",
        description: "",
        createdAt: "2026-08-06T10:00:00Z",
        updatedAt: "2026-08-06T10:00:00Z",
        assetCount: 1,
        parentCollectionId: null,
        collectionKind: "system_favorites" as const,
        systemKey: "default_favorites",
        displayOrder: -1,
      },
      children: [],
    };
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchBrowseNodes.mockResolvedValue([favoriteNode]);
    api.fetchAssetPosition.mockResolvedValue(null);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);

    await screen.findByRole("button", { name: asset.fileName });
    const favoritesButton = sidebarButtonWithTitle("默认收藏");
    if (!favoritesButton) throw new Error("the Favorites source is missing from the sidebar");
    await user.click(favoritesButton);
    fireEvent.change(screen.getByLabelText("搜索图片"), { target: { value: "晚霞" } });
    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({
          filter: expect.objectContaining({ favoriteOnly: true, search: "晚霞" }),
        }),
      ),
    );

    await user.click(await screen.findByRole("button", { name: asset.fileName }));
    await user.click(screen.getByRole("button", { name: "定位图库" }));

    await waitFor(() =>
      expect(api.fetchAssets).toHaveBeenLastCalledWith(
        expect.objectContaining({
          libraryId: library.id,
          filter: expect.objectContaining({
            favoriteOnly: false,
            collectionId: null,
            search: "晚霞",
          }),
        }),
      ),
    );
    expect(
      await screen.findByText(
        `已切换到 ${library.name} / ${asset.relativePath}；该照片不满足当前筛选条件`,
      ),
    ).toBeInTheDocument();
  });

  it("does not apply full-query selection after the query changes", async () => {
    const user = userEvent.setup();
    let resolveFullQuery:
      | ((page: { items: AssetListItem[]; total: number; page: number; pageSize: number }) => void)
      | undefined;
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockImplementation((query: { page: number; pageSize: number }) => {
      if (query.pageSize === 500) {
        return new Promise((resolve) => {
          resolveFullQuery = resolve;
        });
      }
      return Promise.resolve({ items: [asset], total: 1, page: 1, pageSize: 120 });
    });
    render(<App />);

    await screen.findByRole("button", { name: "晚霞.png" });
    await user.click(screen.getByRole("button", { name: "选择全部匹配" }));
    await waitFor(() => expect(resolveFullQuery).toBeDefined());
    fireEvent.change(screen.getByLabelText("搜索图片"), { target: { value: "海边" } });
    await waitFor(() => expect(screen.getByLabelText("搜索图片")).toHaveValue("海边"));

    await act(async () => {
      resolveFullQuery?.({ items: [asset], total: 1, page: 1, pageSize: 500 });
      await Promise.resolve();
    });

    expect(screen.queryByText("已选择 1 张")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "选择全部匹配" })).not.toHaveAttribute(
      "aria-busy",
      "true",
    );
  });

  it("does not apply full-query selection after a terminal refresh", async () => {
    const user = userEvent.setup();
    let resolveFullQuery:
      | ((page: { items: AssetListItem[]; total: number; page: number; pageSize: number }) => void)
      | undefined;
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockImplementation((query: { page: number; pageSize: number }) => {
      if (query.pageSize === 500) {
        return new Promise((resolve) => {
          resolveFullQuery = resolve;
        });
      }
      return Promise.resolve({ items: [asset], total: 1, page: 1, pageSize: 120 });
    });
    render(<App />);

    await screen.findByRole("button", { name: "晚霞.png" });
    await user.click(screen.getByRole("button", { name: "选择全部匹配" }));
    await waitFor(() => expect(resolveFullQuery).toBeDefined());
    act(() => {
      progressListener?.({
        taskId: "scan-refresh",
        libraryId: library.id,
        status: "cancelled",
        stage: "processing",
        discovered: 1,
        processed: 0,
        succeeded: 0,
        failed: 0,
        skipped: 0,
        missing: 0,
        currentPath: null,
        error: null,
      });
    });
    await waitFor(() =>
      expect(
        api.fetchAssets.mock.calls.filter(([query]) => query.pageSize === 120).length,
      ).toBeGreaterThan(1),
    );

    await act(async () => {
      resolveFullQuery?.({ items: [asset], total: 1, page: 1, pageSize: 500 });
      await Promise.resolve();
    });

    expect(screen.queryByText("已选择 1 张")).not.toBeInTheDocument();
  });

  it("cancels a pending full-query selection when the user clears selection", async () => {
    const user = userEvent.setup();
    let resolveFullQuery:
      | ((page: { items: AssetListItem[]; total: number; page: number; pageSize: number }) => void)
      | undefined;
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockImplementation((query: { page: number; pageSize: number }) => {
      if (query.pageSize === 500) {
        return new Promise((resolve) => {
          resolveFullQuery = resolve;
        });
      }
      return Promise.resolve({ items: [asset, secondAsset], total: 2, page: 1, pageSize: 120 });
    });
    render(<App />);

    await user.click(await screen.findByRole("button", { name: "选择 晚霞.png" }));
    await user.click(screen.getByRole("button", { name: "选择全部匹配" }));
    await waitFor(() => expect(resolveFullQuery).toBeDefined());
    await user.click(screen.getAllByRole("button", { name: "清除选择" })[0]);

    await act(async () => {
      resolveFullQuery?.({ items: [asset, secondAsset], total: 2, page: 1, pageSize: 500 });
      await Promise.resolve();
    });

    expect(screen.queryByText("已选择 1 张")).not.toBeInTheDocument();
    expect(screen.queryByText("已选择 2 张")).not.toBeInTheDocument();
  });

  it("keeps the previous explicit selection when a full-query page fails", async () => {
    const user = userEvent.setup();
    const matches = Array.from({ length: 501 }, (_, index) => ({ ...asset, id: 1_000 + index }));
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockImplementation((query: { page: number; pageSize: number }) => {
      if (query.pageSize === 500) {
        if (query.page === 2) return Promise.reject(new Error("later page failed"));
        return Promise.resolve({
          items: matches.slice(0, 500),
          total: matches.length,
          page: 1,
          pageSize: 500,
        });
      }
      return Promise.resolve({
        items: [asset, secondAsset],
        total: matches.length,
        page: 1,
        pageSize: 120,
      });
    });
    render(<App />);

    await user.click(await screen.findByRole("button", { name: "选择 晚霞.png" }));
    await user.click(screen.getByRole("button", { name: "选择全部匹配" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("later page failed");
    expect(screen.getByText("已选择 1 张")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "选择全部匹配" })).toBeEnabled();
  });

  it("surfaces startup errors without hiding the import affordance", async () => {
    api.fetchLibraries.mockRejectedValue(new Error("database unavailable"));
    render(<App />);
    expect(await screen.findByRole("alert")).toHaveTextContent("database unavailable");
    expect(screen.getAllByRole("button", { name: "选择照片文件夹" }).length).toBeGreaterThan(0);
  });

  it("supports explicit multi-selection, blank clearing, and single-image zoom", async () => {
    const user = userEvent.setup();
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: [asset, secondAsset],
      total: 2,
      page: 1,
      pageSize: 200,
    });
    render(<App />);

    let first = await screen.findByRole("button", { name: "晚霞.png" });
    let second = screen.getByRole("button", { name: "海边.png" });
    await user.click(first);
    await waitFor(() => expect(first).toHaveAttribute("aria-current", "true"));
    await user.click(screen.getByRole("button", { name: "选择 晚霞.png" }));
    const selectionActions = screen.getByRole("group", { name: "选择操作" });
    expect(selectionActions).toHaveTextContent("清除选择");
    expect(selectionActions).toHaveTextContent("批量修正");
    expect(selectionActions.closest(".selection-scope-bar")).not.toBeNull();
    expect(document.querySelector(".topbar-browse-controls .segmented")).not.toBeNull();
    expect(screen.queryByRole("button", { name: "分析选中" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "整理预览" })).toBeEnabled();
    fireEvent.change(screen.getByLabelText("搜索图片"), { target: { value: "晚霞" } });
    await user.click(screen.getByRole("button", { name: "筛选 1" }));
    const filterDialog = screen.getByRole("dialog", { name: "当前条件" });
    expect(filterDialog).toHaveTextContent("搜索");
    expect(filterDialog).toHaveTextContent("晚霞");
    await user.click(within(filterDialog).getByRole("button", { name: "移除筛选条件：搜索 晚霞" }));
    expect(screen.getByText("当前没有筛选条件")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "筛选" }));
    fireEvent.change(screen.getByLabelText("搜索图片"), { target: { value: "海边" } });
    await user.click(screen.getByRole("button", { name: "筛选 1" }));
    await user.click(
      within(screen.getByRole("dialog", { name: "当前条件" })).getByRole("button", {
        name: "清除筛选",
      }),
    );
    expect(screen.getByText("当前没有筛选条件")).toBeInTheDocument();
    first = await screen.findByRole("button", { name: "晚霞.png" });
    second = screen.getByRole("button", { name: "海边.png" });
    expect(await screen.findByText("已选择 1 张")).toBeInTheDocument();
    fireEvent.click(second, { ctrlKey: true });
    expect(await screen.findByText("已选择 2 张")).toBeInTheDocument();
    fireEvent.click(first, { ctrlKey: true });
    await waitFor(() => expect(screen.getByText("已选择 1 张")).toBeInTheDocument());
    fireEvent.click(second, { shiftKey: true });
    expect(await screen.findByText("已选择 2 张")).toBeInTheDocument();
    await user.click(screen.getAllByRole("button", { name: "清除选择" })[0]);
    expect(screen.queryByText("已选择 2 张")).not.toBeInTheDocument();

    await user.dblClick(first);
    const filmstrip = await screen.findByLabelText("胶片栏");
    expect(filmstrip).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "晚霞.png" })).toHaveAttribute(
      "aria-current",
      "true",
    );
    expect(screen.getByRole("button", { name: "晚霞.png" })).toHaveClass("is-active");
    expect(
      screen.getByRole("toolbar", { name: "人工标记筛选" }).closest(".content-toolbar"),
    ).not.toBeNull();
    expect(document.querySelector(".photo-app")).not.toHaveClass("has-batch-classification");
    const singleSelection = screen.getByRole("button", { name: "选择 晚霞.png" });
    expect(singleSelection).toHaveClass("single-selection-toggle");
    expect(singleSelection).toHaveClass("single-selection-toolbar-toggle");
    expect(singleSelection.closest(".content-toolbar")).not.toBeNull();
    expect(singleSelection.closest(".single-canvas")).toBeNull();
    expect(singleSelection.querySelector(".single-selection-mark")).not.toBeNull();
    expect(singleSelection).toHaveAttribute("aria-pressed", "false");
    expect(screen.queryByText("已选择 1 张")).not.toBeInTheDocument();
    await user.click(singleSelection);
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "取消选择 晚霞.png" })).toHaveAttribute(
        "aria-pressed",
        "true",
      ),
    );
    expect(await screen.findByText("已选择 1 张")).toBeInTheDocument();
    const filmstripSecond = within(filmstrip).getByRole("button", { name: "海边.png" });
    fireEvent.click(filmstripSecond, { ctrlKey: true });
    await waitFor(() => expect(filmstripSecond).toHaveAttribute("aria-pressed", "true"));
    expect(filmstripSecond).toHaveClass("is-selected");
    expect(filmstripSecond).not.toHaveAttribute("aria-current");
    expect(screen.getByRole("button", { name: "晚霞.png" })).toHaveAttribute(
      "aria-current",
      "true",
    );
    expect(await screen.findByText("已选择 2 张")).toBeInTheDocument();
    fireEvent.wheel(filmstrip, { deltaY: 120, deltaX: 0 });
    expect(filmstrip.scrollLeft).toBe(120);
    expect(screen.getByLabelText("图片导航图")).toBeInTheDocument();
    expect(screen.queryByLabelText("预览缩放工具")).not.toBeInTheDocument();
    expect(api.fetchAssets).toHaveBeenLastCalledWith(
      expect.objectContaining({ page: 1, pageSize: 120 }),
    );
    expect(screen.queryByRole("navigation", { name: "图库分页" })).not.toBeInTheDocument();
    await waitFor(() => expect(api.fetchPreview).toHaveBeenCalledWith(12, "screen"));
    await waitFor(() => expect(api.fetchPreview).toHaveBeenCalledWith(12, "original"));
    await waitFor(() => expect(api.fetchPreview).toHaveBeenCalledWith(13, "original"));
    const previewStage = screen.getByAltText(asset.fileName).closest<HTMLElement>(".zoom-stage");
    expect(previewStage).not.toBeNull();
    const getBoundingClientRect = vi.spyOn(previewStage as HTMLElement, "getBoundingClientRect");
    getBoundingClientRect.mockReturnValue({
      width: 640,
      height: 480,
      top: 0,
      right: 640,
      bottom: 480,
      left: 0,
      x: 0,
      y: 0,
      toJSON: () => ({}),
    });
    fireEvent.resize(window);
    const zoomLabel = document.querySelector<HTMLElement>(".preview-navigator-zoom-label");
    expect(zoomLabel).not.toBeNull();
    await waitFor(() => expect(zoomLabel?.textContent).toBe("50.67%"));
    const previewImage = screen.getByAltText(asset.fileName) as HTMLImageElement;
    Object.defineProperty(previewImage, "naturalWidth", { configurable: true, value: 800 });
    Object.defineProperty(previewImage, "naturalHeight", { configurable: true, value: 1200 });
    fireEvent.load(previewImage);
    expect(zoomLabel).toHaveTextContent("50.67%");
    const zoomBeforeWheel = zoomLabel?.textContent;
    fireEvent.doubleClick(await screen.findByAltText(asset.fileName), {
      clientX: 160,
      clientY: 120,
    });
    await waitFor(() => expect(screen.getByText("100%")).toBeInTheDocument());
    await waitFor(() => expect(api.fetchPreview).toHaveBeenCalledWith(12, "original"));
    await waitFor(() => expect(api.fetchPreview).toHaveBeenCalledWith(13, "original"));
    expect(previewImage.style.left).toContain("155.7894736842105px");
    expect(previewImage.style.top).toContain("116.8421052631579px");
    expect(previewImage.style.width).toBe("1200px");
    expect(previewImage.style.marginLeft).toBe("-600px");
    fireEvent(
      previewStage as HTMLElement,
      new MouseEvent("pointerdown", {
        bubbles: true,
        cancelable: true,
        clientX: 0,
        clientY: 0,
      }),
    );
    fireEvent(
      previewStage as HTMLElement,
      new MouseEvent("pointermove", {
        bubbles: true,
        clientX: -500,
        clientY: -500,
      }),
    );
    expect(previewImage.style.left).toBe("calc(50% - 280px)");
    expect(previewImage.style.top).toBe("calc(50% - 160px)");
    fireEvent(
      previewStage as HTMLElement,
      new MouseEvent("pointerup", { bubbles: true, clientX: -500, clientY: -500 }),
    );
    fireEvent.wheel(previewStage as HTMLElement, { deltaY: 120 });
    await waitFor(() => expect(zoomLabel).toHaveTextContent("90.85%"));
    const zoomedOutMaxX = (1200 * Math.exp(-120 * 0.0008) - 640) / 2;
    expect(previewImage.style.left).toMatch(/^calc\(50% - /);
    expect(
      Number.parseFloat(previewImage.style.left.match(/ - ([\d.]+)px/)?.[1] ?? "NaN"),
    ).toBeCloseTo(zoomedOutMaxX, 10);
    fireEvent.doubleClick(await screen.findByAltText(asset.fileName));
    await waitFor(() => expect(zoomLabel?.textContent).toBe(zoomBeforeWheel));
    fireEvent.wheel(previewStage as HTMLElement, { deltaY: -120 });
    await waitFor(() => expect(zoomLabel?.textContent).not.toBe(zoomBeforeWheel));
    expect(
      api.fetchPreview.mock.calls.filter((call) => call[0] === 12 && call[1] === "original"),
    ).toHaveLength(1);
    expect(screen.queryByRole("combobox", { name: "缩放比例" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "放大预览" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "缩小预览" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "海边.png" }));
    await waitFor(() => expect(zoomLabel?.textContent).toBe(zoomBeforeWheel));
    expect(
      api.fetchPreview.mock.calls.filter((call) => call[0] === 13 && call[1] === "original"),
    ).toHaveLength(1);
    expect(api.fetchPreview).toHaveBeenCalledWith(13, "screen");
    expect(screen.getByRole("button", { name: "海边.png" })).toHaveAttribute(
      "aria-current",
      "true",
    );
    await waitFor(() =>
      expect(screen.getByRole("heading", { name: secondAsset.fileName })).toBeInTheDocument(),
    );
    await waitFor(() =>
      expect(document.querySelector<HTMLImageElement>(".zoom-stage .preview-image")?.alt).toBe(
        secondAsset.fileName,
      ),
    );
    await user.keyboard("{ArrowLeft}");
    await waitFor(() =>
      expect(screen.getByRole("heading", { name: asset.fileName })).toBeInTheDocument(),
    );
    expect(screen.getByRole("button", { name: asset.fileName })).toHaveAttribute(
      "aria-current",
      "true",
    );
    await user.keyboard("{ArrowRight}");
    await waitFor(() =>
      expect(screen.getByRole("heading", { name: secondAsset.fileName })).toBeInTheDocument(),
    );
    expect(screen.getByRole("button", { name: secondAsset.fileName })).toHaveAttribute(
      "aria-current",
      "true",
    );
    await user.keyboard("{Escape}");
    expect(screen.getByLabelText("图片网格")).toBeInTheDocument();
    getBoundingClientRect.mockRestore();
  });

  it("loads a viewport-sized preview window and keeps the active filmstrip tile centered", async () => {
    const previewAssets = Array.from({ length: 240 }, (_, index) => ({
      ...asset,
      id: 20_000 + index,
      fileName: `窗口-${index}.png`,
      relativePath: `窗口-${index}.png`,
      absolutePath: `C:\\fixtures\\中文 图库\\窗口-${index}.png`,
      // Distinct capture days so the scrub bubble's sort context line
      // ("拍摄时间：…") can be tied back to the photo under the thumb.
      captureTime: `2026-06-${String((index % 28) + 1).padStart(2, "0")}T18:30:00`,
    }));
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockImplementation((query: { page: number; pageSize: number }) => {
      const start = (query.page - 1) * query.pageSize;
      return Promise.resolve({
        items: previewAssets.slice(start, start + query.pageSize),
        total: previewAssets.length,
        page: query.page,
        pageSize: query.pageSize,
      });
    });
    const user = userEvent.setup();
    render(<App />);

    await user.dblClick(await screen.findByRole("button", { name: "窗口-119.png" }));
    const filmstrip = await screen.findByLabelText("胶片栏");
    let viewportWidth = 1_862;
    Object.defineProperty(filmstrip, "clientWidth", {
      configurable: true,
      get: () => viewportWidth,
    });
    // Track mode sizes the scrollbar from the whole result set (240 photos).
    Object.defineProperty(filmstrip, "scrollWidth", {
      configurable: true,
      get: () => 240 * 93,
    });
    const stripRect = () => ({
      x: 0,
      y: 0,
      left: 0,
      top: 0,
      right: viewportWidth,
      bottom: 116,
      width: viewportWidth,
      height: 116,
      toJSON: () => ({}),
    });
    const stripRectSpy = vi.spyOn(filmstrip, "getBoundingClientRect").mockImplementation(stripRect);
    const originalButtonRect = HTMLButtonElement.prototype.getBoundingClientRect;
    const buttonRectSpy = vi
      .spyOn(HTMLButtonElement.prototype, "getBoundingClientRect")
      .mockImplementation(function (this: HTMLButtonElement) {
        // Each tile button now sits inside a `.filmstrip-tile` wrapper that also
        // carries the star row underneath it.
        if (this.parentElement?.parentElement !== filmstrip) {
          return originalButtonRect.call(this);
        }
        // Absolute tile positions (result index * pitch) mirror the track-mode
        // layout where margins pin each tile to its result position.
        const position = Number(this.dataset.resultIndex ?? "0");
        const edgeSpace =
          Number.parseFloat(filmstrip.style.getPropertyValue("--filmstrip-edge-space")) || 0;
        const left = edgeSpace + position * 93 - filmstrip.scrollLeft;
        return {
          x: left,
          y: 0,
          left,
          top: 0,
          right: left + 88,
          bottom: 78,
          width: 88,
          height: 78,
          toJSON: () => ({}),
        } as DOMRect;
      });

    const activeCenterError = () => {
      const active = filmstrip.querySelector<HTMLButtonElement>('button[aria-current="true"]');
      if (!active) return Number.POSITIVE_INFINITY;
      const strip = stripRect();
      const button = active.getBoundingClientRect();
      return Math.abs(button.left + button.width / 2 - (strip.left + viewportWidth / 2));
    };

    try {
      fireEvent.resize(window);
      await waitFor(() =>
        expect(api.fetchAssets).toHaveBeenCalledWith(
          expect.objectContaining({ page: 2, pageSize: 120 }),
        ),
      );
      await waitFor(() => expect(within(filmstrip).getAllByRole("button")).toHaveLength(27));
      expect(within(filmstrip).getByRole("button", { name: "窗口-106.png" })).toBeInTheDocument();
      expect(within(filmstrip).getByRole("button", { name: "窗口-132.png" })).toBeInTheDocument();
      expect(activeCenterError()).toBe(0);

      await user.click(within(filmstrip).getByRole("button", { name: "窗口-120.png" }));
      fireEvent.keyDown(window, { key: "ArrowRight" });
      await waitFor(() =>
        expect(within(filmstrip).getByRole("button", { name: "窗口-121.png" })).toHaveAttribute(
          "aria-current",
          "true",
        ),
      );
      expect(activeCenterError()).toBe(0);

      for (let step = 0; step < 3; step += 1) {
        fireEvent.keyDown(window, { key: "ArrowRight" });
      }
      await waitFor(() =>
        expect(within(filmstrip).getByRole("button", { name: "窗口-124.png" })).toHaveAttribute(
          "aria-current",
          "true",
        ),
      );
      await waitFor(() =>
        expect(within(filmstrip).getByRole("button", { name: "窗口-137.png" })).toBeInTheDocument(),
      );

      for (let step = 0; step < 3; step += 1) {
        fireEvent.keyDown(window, { key: "ArrowLeft" });
      }
      await waitFor(() =>
        expect(within(filmstrip).getByRole("button", { name: "窗口-121.png" })).toHaveAttribute(
          "aria-current",
          "true",
        ),
      );
      expect(activeCenterError()).toBe(0);

      viewportWidth = 500;
      fireEvent.resize(window);
      await waitFor(() => expect(within(filmstrip).getAllByRole("button")).toHaveLength(11));
      expect(filmstrip.style.getPropertyValue("--filmstrip-edge-space")).toBe("206px");
      expect(activeCenterError()).toBe(0);
      const centeredScrollLeft = filmstrip.scrollLeft;
      fireEvent.wheel(filmstrip, { deltaY: 120, deltaX: 0 });
      expect(filmstrip.scrollLeft).toBe(centeredScrollLeft + 120);
      expect(activeCenterError()).toBe(120);

      // Thumb scrubbing maps onto the result index: one drag jumps the window
      // straight to the photo under the thumb instead of walking there. A drag
      // starts with a mouse press, which also disambiguates it from wheel pans.
      fireEvent.mouseDown(filmstrip);
      const initialEdgeAnchor = within(filmstrip).getByRole("button", {
        name: "窗口-126.png",
      });
      filmstrip.scrollLeft = 128 * 93;
      const anchorLeft = initialEdgeAnchor.getBoundingClientRect().left;
      fireEvent.scroll(filmstrip);
      await waitFor(() =>
        expect(within(filmstrip).getByRole("button", { name: "窗口-131.png" })).toBeInTheDocument(),
      );
      // The tile under the thumb keeps its place while the window slides in
      // behind it: absolute tile positions need no scroll compensation.
      expect(
        within(filmstrip).getByRole("button", { name: "窗口-126.png" }).getBoundingClientRect()
          .left,
      ).toBe(anchorLeft);
      // Scrubbing is browsing: once the drag settles, the photo under the thumb
      // becomes the photo on screen — the same view the grid would show for it.
      await waitFor(() =>
        expect(within(filmstrip).getByRole("button", { name: "窗口-128.png" })).toHaveAttribute(
          "aria-current",
          "true",
        ),
      );

      // The scrub bubble reads the same sort-key context line the grid card
      // shows for the photo under the thumb (window-128 → capture day 17).
      await waitFor(() => {
        const hint = document.querySelector<HTMLElement>(".filmstrip-scroll-hint");
        expect(hint?.classList.contains("is-visible")).toBe(true);
        expect(hint?.textContent).toContain("拍摄时间：2026/06/17");
      });

      // ...and the thumb runs all the way to the last photo in one drag.
      filmstrip.scrollLeft = 239 * 93;
      fireEvent.scroll(filmstrip);
      await waitFor(() =>
        expect(within(filmstrip).getByRole("button", { name: "窗口-239.png" })).toBeInTheDocument(),
      );
      await waitFor(() =>
        expect(within(filmstrip).getByRole("button", { name: "窗口-239.png" })).toHaveAttribute(
          "aria-current",
          "true",
        ),
      );
      // Unloaded gaps keep their width through tile margins: the previously
      // active photo (position 128) stays pinned at 128 * 93 and the jumped-in
      // window starts right after the gap instead of creeping up tile by tile.
      const tilesAfterJump = within(filmstrip).getAllByRole("button");
      expect(tilesAfterJump[0]?.parentElement?.style.marginLeft).toBe(`${128 * 93}px`);
      expect(
        within(filmstrip).getByRole("button", { name: "窗口-234.png" }).parentElement?.style
          .marginLeft,
      ).toBe(`${(234 - 128 - 1) * 93}px`);
    } finally {
      buttonRectSpy.mockRestore();
      stripRectSpy.mockRestore();
    }
  });

  it("keeps the first and last result centered when navigating at true filmstrip ends", async () => {
    const edgeAssets = Array.from({ length: 3 }, (_, index) => ({
      ...asset,
      id: 30_000 + index,
      fileName: `边界-${index}.png`,
      relativePath: `边界-${index}.png`,
      absolutePath: `C:\\fixtures\\中文 图库\\边界-${index}.png`,
    }));
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({
      items: edgeAssets,
      total: edgeAssets.length,
      page: 1,
      pageSize: 200,
    });
    const user = userEvent.setup();
    render(<App />);

    await user.dblClick(await screen.findByRole("button", { name: "边界-0.png" }));
    const filmstrip = await screen.findByLabelText("胶片栏");
    const viewportWidth = 500;
    Object.defineProperty(filmstrip, "clientWidth", {
      configurable: true,
      get: () => viewportWidth,
    });
    vi.spyOn(filmstrip, "getBoundingClientRect").mockReturnValue({
      x: 0,
      y: 0,
      left: 0,
      top: 0,
      right: viewportWidth,
      bottom: 116,
      width: viewportWidth,
      height: 116,
      toJSON: () => ({}),
    });
    const originalButtonRect = HTMLButtonElement.prototype.getBoundingClientRect;
    const buttonRectSpy = vi
      .spyOn(HTMLButtonElement.prototype, "getBoundingClientRect")
      .mockImplementation(function (this: HTMLButtonElement) {
        // Each tile button now sits inside a `.filmstrip-tile` wrapper that also
        // carries the star row underneath it.
        if (this.parentElement?.parentElement !== filmstrip) {
          return originalButtonRect.call(this);
        }
        // Absolute tile positions (result index * pitch) mirror the track-mode
        // layout where margins pin each tile to its result position.
        const position = Number(this.dataset.resultIndex ?? "0");
        const edgeSpace =
          Number.parseFloat(filmstrip.style.getPropertyValue("--filmstrip-edge-space")) || 0;
        const left = edgeSpace + position * 93 - filmstrip.scrollLeft;
        return {
          x: left,
          y: 0,
          left,
          top: 0,
          right: left + 88,
          bottom: 78,
          width: 88,
          height: 78,
          toJSON: () => ({}),
        } as DOMRect;
      });

    const activeCenterError = () => {
      const active = filmstrip.querySelector<HTMLButtonElement>('button[aria-current="true"]');
      if (!active) return Number.POSITIVE_INFINITY;
      const button = active.getBoundingClientRect();
      return Math.abs(button.left + button.width / 2 - viewportWidth / 2);
    };

    try {
      fireEvent.resize(window);
      await waitFor(() => expect(activeCenterError()).toBe(0));
      await user.click(within(filmstrip).getByRole("button", { name: "边界-2.png" }));
      await waitFor(() => expect(activeCenterError()).toBe(0));
      expect(within(filmstrip).getByRole("button", { name: "边界-2.png" })).toHaveAttribute(
        "aria-current",
        "true",
      );
      await user.click(within(filmstrip).getByRole("button", { name: "边界-0.png" }));
      await waitFor(() => expect(activeCenterError()).toBe(0));
      expect(within(filmstrip).getByRole("button", { name: "边界-0.png" })).toHaveAttribute(
        "aria-current",
        "true",
      );
      expect(api.fetchAssets).not.toHaveBeenCalledWith(expect.objectContaining({ page: 2 }));
    } finally {
      buttonRectSpy.mockRestore();
    }
  });

  it("keeps filmstrip metrics intact when a resize lands while the strip has no tiles", async () => {
    const previewAssets = Array.from({ length: 240 }, (_, index) => ({
      ...asset,
      id: 21_000 + index,
      fileName: `度量-${index}.png`,
      relativePath: `度量-${index}.png`,
      absolutePath: `C:\\fixtures\\中文 图库\\度量-${index}.png`,
    }));
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockImplementation((query: { page: number; pageSize: number }) => {
      const start = (query.page - 1) * query.pageSize;
      return Promise.resolve({
        items: previewAssets.slice(start, start + query.pageSize),
        total: previewAssets.length,
        page: query.page,
        pageSize: query.pageSize,
      });
    });
    const user = userEvent.setup();
    render(<App />);

    await user.dblClick(await screen.findByRole("button", { name: "度量-119.png" }));
    const filmstrip = await screen.findByLabelText("胶片栏");
    const viewportWidth = 500;
    Object.defineProperty(filmstrip, "clientWidth", {
      configurable: true,
      get: () => viewportWidth,
    });
    const stripRectSpy = vi.spyOn(filmstrip, "getBoundingClientRect").mockReturnValue({
      x: 0,
      y: 0,
      left: 0,
      top: 0,
      right: viewportWidth,
      bottom: 116,
      width: viewportWidth,
      height: 116,
      toJSON: () => ({}),
    } as DOMRect);
    const originalButtonRect = HTMLButtonElement.prototype.getBoundingClientRect;
    const buttonRectSpy = vi
      .spyOn(HTMLButtonElement.prototype, "getBoundingClientRect")
      .mockImplementation(function (this: HTMLButtonElement) {
        if (this.parentElement?.parentElement !== filmstrip) {
          return originalButtonRect.call(this);
        }
        // Absolute tile positions (result index * pitch) mirror the track-mode
        // layout where margins pin each tile to its result position.
        const position = Number(this.dataset.resultIndex ?? "0");
        const edgeSpace =
          Number.parseFloat(filmstrip.style.getPropertyValue("--filmstrip-edge-space")) || 0;
        const left = edgeSpace + position * 93 - filmstrip.scrollLeft;
        return {
          x: left,
          y: 0,
          left,
          top: 0,
          right: left + 88,
          bottom: 78,
          width: 88,
          height: 78,
          toJSON: () => ({}),
        } as DOMRect;
      });

    try {
      fireEvent.resize(window);
      await waitFor(() => expect(within(filmstrip).getAllByRole("button")).toHaveLength(11));
      expect(filmstrip.style.getPropertyValue("--filmstrip-edge-space")).toBe("206px");

      // A background refresh can briefly empty the strip. A resize that lands in
      // that moment must not treat the whole filmstrip as one giant tile: the
      // inflated pitch used to collapse the window to 7 tiles and pin the row
      // against the left edge.
      const realGetComputedStyle = window.getComputedStyle.bind(window);
      const querySpy = vi.spyOn(filmstrip, "querySelector").mockReturnValue(null);
      const computedSpy = vi
        .spyOn(window, "getComputedStyle")
        .mockImplementation((element: Element) => {
          if (element === filmstrip) {
            return { width: "1050px", columnGap: "5px" } as unknown as CSSStyleDeclaration;
          }
          return realGetComputedStyle(element);
        });
      fireEvent.resize(window);
      computedSpy.mockRestore();
      querySpy.mockRestore();

      expect(filmstrip.style.getPropertyValue("--filmstrip-edge-space")).toBe("206px");
      expect(within(filmstrip).getAllByRole("button")).toHaveLength(11);

      fireEvent.keyDown(window, { key: "ArrowRight" });
      await waitFor(() =>
        expect(within(filmstrip).getByRole("button", { name: "度量-120.png" })).toHaveAttribute(
          "aria-current",
          "true",
        ),
      );
      expect(within(filmstrip).getAllByRole("button")).toHaveLength(11);
    } finally {
      buttonRectSpy.mockRestore();
      stripRectSpy.mockRestore();
    }
  });

  it("resizes both side panels from border hit areas with accessible controls", async () => {
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);

    const leftHandle = await screen.findByRole("separator", { name: "调整左侧面板宽度" });
    const rightHandle = screen.getByRole("separator", { name: "调整右侧面板宽度" });
    const sidebarHandle = screen.getByRole("separator", { name: "调整图库与筛选高度" });
    expect(leftHandle).toHaveClass("panel-resize-handle-left");
    expect(rightHandle).toHaveClass("panel-resize-handle-right");
    expect(leftHandle).toHaveAttribute("title", "拖动调整左侧图库与筛选宽度");
    expect(rightHandle).toHaveAttribute("title", "拖动调整右侧信息宽度");
    expect(sidebarHandle).toHaveClass("sidebar-vertical-resize-handle");
    expect(sidebarHandle).toHaveAttribute("aria-orientation", "horizontal");
    expect(sidebarHandle).toHaveAttribute("aria-valuenow", "33");
    expect(sidebarHandle).toHaveAttribute("aria-valuetext", "图库 33%，筛选 67%");
    const sidebar = sidebarHandle.closest<HTMLElement>(".left-panel");
    expect(sidebar?.style.getPropertyValue("--sidebar-library-track")).toBe(`${1 / 3}fr`);
    expect(sidebar?.style.getPropertyValue("--sidebar-filter-track")).toBe(`${1 - 1 / 3}fr`);
    expect(leftHandle).toHaveAttribute("aria-valuenow", "270");
    expect(rightHandle).toHaveAttribute("aria-valuenow", "320");

    act(() => fireEvent.keyDown(leftHandle, { key: "ArrowRight" }));
    expect(leftHandle).toHaveAttribute("aria-valuenow", "286");

    act(() => fireEvent.keyDown(rightHandle, { key: "ArrowLeft" }));
    expect(rightHandle).toHaveAttribute("aria-valuenow", "336");

    const libraryModule = sidebar?.querySelector<HTMLElement>(".sidebar-library-module");
    const filterModule = sidebar?.querySelector<HTMLElement>(".sidebar-filter-module");
    expect(libraryModule).not.toBeNull();
    expect(filterModule).not.toBeNull();
    const libraryRect = vi
      .spyOn(libraryModule as HTMLElement, "getBoundingClientRect")
      .mockReturnValue({ height: 400 } as DOMRect);
    const filterRect = vi
      .spyOn(filterModule as HTMLElement, "getBoundingClientRect")
      .mockReturnValue({ height: 400 } as DOMRect);

    act(() => fireEvent.keyDown(sidebarHandle, { key: "ArrowDown" }));
    expect(sidebarHandle).toHaveAttribute("aria-valuenow", "35");

    const startEvent = new Event("pointerdown", { bubbles: true, cancelable: true });
    Object.defineProperties(startEvent, {
      pointerId: { value: 1 },
      clientY: { value: 100 },
      button: { value: 0 },
    });
    act(() => fireEvent(sidebarHandle, startEvent));
    const moveEvent = new Event("pointermove");
    Object.defineProperties(moveEvent, {
      pointerId: { value: 1 },
      clientY: { value: 180 },
    });
    act(() => document.dispatchEvent(moveEvent));
    expect(sidebarHandle).toHaveAttribute("aria-valuenow", "60");
    const endEvent = new Event("pointerup");
    Object.defineProperty(endEvent, "pointerId", { value: 1 });
    act(() => document.dispatchEvent(endEvent));
    libraryRect.mockRestore();
    filterRect.mockRestore();
  });

  it("toggles favorites and refreshes the default favorite count", async () => {
    const user = userEvent.setup();
    const favoriteCollection = {
      id: 100,
      name: "默认收藏",
      description: "",
      createdAt: "2026-08-06T10:00:00Z",
      updatedAt: "2026-08-06T10:00:00Z",
      assetCount: 0,
      parentCollectionId: null,
      collectionKind: "system_favorites" as const,
      systemKey: "default_favorites",
      displayOrder: -1,
    };
    let favoritePersisted = false;
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    api.setAssetFavorite.mockImplementation(async (_assetId: number, favorite: boolean) => {
      favoritePersisted = favorite;
      return favorite;
    });
    api.fetchCollections.mockImplementation(async () => [
      { ...favoriteCollection, assetCount: favoritePersisted ? 1 : 0 },
    ]);
    api.fetchBrowseNodes.mockImplementation(async () => [
      {
        kind: "collection",
        collection: { ...favoriteCollection, assetCount: favoritePersisted ? 1 : 0 },
        children: [],
      },
    ]);
    api.fetchFavoriteAssetIds.mockImplementation(async () => (favoritePersisted ? [asset.id] : []));
    render(<App />);

    expect(await screen.findByTitle("默认收藏")).toHaveTextContent("0");

    const browseRequestsBeforeFavorite = api.fetchBrowseNodes.mock.calls.length;
    const favorite = await screen.findByRole("button", { name: "收藏 晚霞.png" });
    expect(favorite).toHaveAttribute("aria-pressed", "false");
    await user.click(favorite);

    expect(api.setAssetFavorite).toHaveBeenCalledWith(asset.id, true);
    expect(screen.getByRole("button", { name: "取消收藏 晚霞.png" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    await waitFor(() => expect(screen.getByTitle("默认收藏")).toHaveTextContent("1"));
    expect(api.fetchBrowseNodes.mock.calls.length).toBeGreaterThan(browseRequestsBeforeFavorite);
    expect(api.updateAssetRating).not.toHaveBeenCalled();
  });

  it("preserves a newer library selection and its selected assets when removal completes", async () => {
    const user = userEvent.setup();
    const libraryB: LibrarySummary = {
      ...library,
      id: 8,
      name: "图库 B",
      rootPath: "C:\\fixtures\\图库 B",
      sourcePath: "C:\\fixtures\\图库 B",
      sourceIdentityKey: "c:/fixtures/图库 b",
    };
    const libraryC: LibrarySummary = {
      ...library,
      id: 9,
      name: "图库 C",
      rootPath: "C:\\fixtures\\图库 C",
      sourcePath: "C:\\fixtures\\图库 C",
      sourceIdentityKey: "c:/fixtures/图库 c",
    };
    const cAsset: AssetListItem = {
      ...asset,
      id: 99,
      libraryId: libraryC.id,
      absolutePath: `${libraryC.sourcePath}\\相机C.png`,
      relativePath: "相机C.png",
      fileName: "相机C.png",
    };
    let resolveRemoval: ((removed: boolean) => void) | undefined;
    const removal = new Promise<boolean>((resolve) => {
      resolveRemoval = resolve;
    });
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(true);
    api.fetchLibraries.mockResolvedValue([library, libraryB, libraryC]);
    api.fetchAssets.mockImplementation((query: { libraryId: number | null }) =>
      Promise.resolve(
        query.libraryId === libraryC.id
          ? { items: [cAsset], total: 1, page: 1, pageSize: 200 }
          : { items: [asset], total: 1, page: 1, pageSize: 200 },
      ),
    );
    api.removeLibrary.mockImplementationOnce(() => removal);
    render(<App />);

    await screen.findByRole("button", { name: asset.fileName });
    await user.click(screen.getByRole("button", { name: "中文 图库图库菜单" }));
    await user.click(screen.getByRole("button", { name: "从图库移除" }));
    await waitFor(() => expect(api.removeLibrary).toHaveBeenCalledWith(library.id));

    const libraryCButton = sidebarButtonWithTitle(libraryC.sourcePath);
    if (!libraryCButton) throw new Error("library C is missing from the sidebar");
    await user.click(libraryCButton);
    await user.click(await screen.findByRole("button", { name: `选择 ${cAsset.fileName}` }));
    expect(await screen.findByText("已选择 1 张")).toBeInTheDocument();

    if (!resolveRemoval) throw new Error("the deferred library removal did not start");
    await act(async () => {
      resolveRemoval?.(true);
    });

    await waitFor(() =>
      expect(sidebarButtonWithTitle(libraryC.sourcePath)).toHaveClass("is-active"),
    );
    expect(sidebarButtonWithTitle(libraryB.sourcePath)).not.toHaveClass("is-active");
    expect(screen.getByText("已选择 1 张")).toBeInTheDocument();
    confirm.mockRestore();
  });

  it("preserves a newer Favorites source when library removal completes", async () => {
    const user = userEvent.setup();
    const favoriteNode = {
      kind: "collection" as const,
      collection: {
        id: 100,
        name: "默认收藏",
        description: "",
        createdAt: "2026-08-06T10:00:00Z",
        updatedAt: "2026-08-06T10:00:00Z",
        assetCount: 1,
        parentCollectionId: null,
        collectionKind: "system_favorites" as const,
        systemKey: "default_favorites",
        displayOrder: -1,
      },
      children: [],
    };
    let resolveRemoval: ((removed: boolean) => void) | undefined;
    const removal = new Promise<boolean>((resolve) => {
      resolveRemoval = resolve;
    });
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(true);
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchBrowseNodes.mockResolvedValue([favoriteNode]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    api.removeLibrary.mockImplementationOnce(() => removal);
    render(<App />);

    await screen.findByRole("button", { name: asset.fileName });
    await user.click(screen.getByRole("button", { name: "中文 图库图库菜单" }));
    await user.click(screen.getByRole("button", { name: "从图库移除" }));
    await waitFor(() => expect(api.removeLibrary).toHaveBeenCalledWith(library.id));

    const favoritesButton = sidebarButtonWithTitle("默认收藏");
    if (!favoritesButton) throw new Error("the Favorites source is missing from the sidebar");
    await user.click(favoritesButton);
    await waitFor(() => expect(favoritesButton).toHaveClass("is-active"));
    expect(api.fetchAssets).toHaveBeenLastCalledWith(
      expect.objectContaining({
        libraryId: null,
        filter: expect.objectContaining({ favoriteOnly: true, collectionId: null }),
      }),
    );

    if (!resolveRemoval) throw new Error("the deferred library removal did not start");
    await act(async () => {
      resolveRemoval?.(true);
    });

    await waitFor(() => expect(sidebarButtonWithTitle("默认收藏")).toHaveClass("is-active"));
    expect(sidebarButtonWithTitle(library.sourcePath)).toBeUndefined();
    confirm.mockRestore();
  });

  it("preserves a newer collection source when library removal completes", async () => {
    const user = userEvent.setup();
    const collectionNode = {
      kind: "collection" as const,
      collection: {
        id: 101,
        name: "旅行收藏夹",
        description: "",
        createdAt: "2026-08-06T10:00:00Z",
        updatedAt: "2026-08-06T10:00:00Z",
        assetCount: 1,
        parentCollectionId: null,
        collectionKind: "manual" as const,
        systemKey: null,
        displayOrder: 0,
      },
      children: [],
    };
    let resolveRemoval: ((removed: boolean) => void) | undefined;
    const removal = new Promise<boolean>((resolve) => {
      resolveRemoval = resolve;
    });
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(true);
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchBrowseNodes.mockResolvedValue([collectionNode]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    api.removeLibrary.mockImplementationOnce(() => removal);
    render(<App />);

    await screen.findByRole("button", { name: asset.fileName });
    await user.click(screen.getByRole("button", { name: "中文 图库图库菜单" }));
    await user.click(screen.getByRole("button", { name: "从图库移除" }));
    await waitFor(() => expect(api.removeLibrary).toHaveBeenCalledWith(library.id));

    const collectionButton = sidebarButtonWithTitle("旅行收藏夹");
    if (!collectionButton) throw new Error("the collection source is missing from the sidebar");
    await user.click(collectionButton);
    await waitFor(() => expect(collectionButton).toHaveClass("is-active"));
    expect(api.fetchAssets).toHaveBeenLastCalledWith(
      expect.objectContaining({
        libraryId: null,
        filter: expect.objectContaining({ favoriteOnly: false, collectionId: 101 }),
      }),
    );

    if (!resolveRemoval) throw new Error("the deferred library removal did not start");
    await act(async () => {
      resolveRemoval?.(true);
    });

    await waitFor(() => expect(sidebarButtonWithTitle("旅行收藏夹")).toHaveClass("is-active"));
    expect(sidebarButtonWithTitle(library.sourcePath)).toBeUndefined();
    confirm.mockRestore();
  });

  it("falls back when the currently selected library is removed", async () => {
    const user = userEvent.setup();
    const fallbackLibrary: LibrarySummary = {
      ...library,
      id: 8,
      name: "备用图库",
      rootPath: "C:\\fixtures\\备用图库",
      sourcePath: "C:\\fixtures\\备用图库",
      sourceIdentityKey: "c:/fixtures/备用图库",
    };
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(true);
    let availableLibraries = [library, fallbackLibrary];
    api.fetchLibraries.mockImplementation(async () => availableLibraries);
    api.removeLibrary.mockImplementation(async (libraryId: number) => {
      const nextLibraries = availableLibraries.filter((item) => item.id !== libraryId);
      const removed = nextLibraries.length !== availableLibraries.length;
      availableLibraries = nextLibraries;
      return removed;
    });
    render(<App />);

    await waitFor(() => expect(sidebarButtonWithTitle(library.sourcePath)).toBeDefined());
    await user.click(screen.getByRole("button", { name: "中文 图库图库菜单" }));
    await user.click(screen.getByRole("button", { name: "从图库移除" }));

    await waitFor(() =>
      expect(sidebarButtonWithTitle(fallbackLibrary.sourcePath)).toHaveClass("is-active"),
    );
    expect(sidebarButtonWithTitle(library.sourcePath)).toBeUndefined();
    confirm.mockRestore();
  });

  it("removes a library through its menu without touching source files", async () => {
    const user = userEvent.setup();
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(true);
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);

    await screen.findByRole("button", { name: "晚霞.png" });
    await user.click(screen.getByRole("button", { name: "中文 图库图库菜单" }));
    expect(screen.getByRole("menu")).toBeInTheDocument();
    fireEvent.pointerDown(document.body);
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "中文 图库图库菜单" }));
    await user.click(screen.getByRole("button", { name: "从图库移除" }));

    expect(api.removeLibrary).toHaveBeenCalledWith(7);
    expect(confirm).toHaveBeenCalled();
    confirm.mockRestore();
  });

  it("asks before removing child libraries and removes a cascade from the leaves upward", async () => {
    const user = userEvent.setup();
    const childLibrary: LibrarySummary = {
      ...library,
      id: 8,
      name: "子图库",
      rootPath: "C:\\fixtures\\中文 图库\\子图库",
      sourcePath: "C:\\fixtures\\中文 图库\\子图库",
      sourceIdentityKey: "c:/fixtures/中文 图库/子图库",
      parentLibraryId: library.id,
    };
    const nestedLibrary: LibrarySummary = {
      ...childLibrary,
      id: 9,
      name: "嵌套子图库",
      rootPath: "C:\\fixtures\\中文 图库\\子图库\\嵌套",
      sourcePath: "C:\\fixtures\\中文 图库\\子图库\\嵌套",
      sourceIdentityKey: "c:/fixtures/中文 图库/子图库/嵌套",
      parentLibraryId: childLibrary.id,
    };
    const confirm = vi.spyOn(window, "confirm").mockReturnValueOnce(true).mockReturnValueOnce(true);
    api.fetchLibraries.mockResolvedValue([library, childLibrary, nestedLibrary]);
    render(<App />);

    await screen.findByText("嵌套子图库");
    await user.click(screen.getByRole("button", { name: "中文 图库图库菜单" }));
    await user.click(screen.getByRole("button", { name: "从图库移除" }));

    await waitFor(() => expect(api.removeLibrary).toHaveBeenCalledTimes(3));
    expect(api.removeLibrary).toHaveBeenNthCalledWith(1, nestedLibrary.id);
    expect(api.removeLibrary).toHaveBeenNthCalledWith(2, childLibrary.id);
    expect(api.removeLibrary).toHaveBeenNthCalledWith(3, library.id);
    expect(confirm).toHaveBeenNthCalledWith(2, expect.stringContaining("2 个子图库"));
    confirm.mockRestore();
  });

  it("keeps child libraries when the parent removal asks to remove them and the answer is no", async () => {
    const user = userEvent.setup();
    const childLibrary: LibrarySummary = {
      ...library,
      id: 8,
      name: "子图库",
      rootPath: "C:\\fixtures\\中文 图库\\子图库",
      sourcePath: "C:\\fixtures\\中文 图库\\子图库",
      sourceIdentityKey: "c:/fixtures/中文 图库/子图库",
      parentLibraryId: library.id,
    };
    const confirm = vi
      .spyOn(window, "confirm")
      .mockReturnValueOnce(true)
      .mockReturnValueOnce(false);
    api.fetchLibraries.mockResolvedValue([library, childLibrary]);
    render(<App />);

    await screen.findByText("子图库");
    await user.click(screen.getByRole("button", { name: "中文 图库图库菜单" }));
    await user.click(screen.getByRole("button", { name: "从图库移除" }));

    await waitFor(() => expect(api.removeLibrary).toHaveBeenCalledTimes(1));
    expect(api.removeLibrary).toHaveBeenCalledWith(library.id);
    expect(confirm).toHaveBeenNthCalledWith(2, expect.stringContaining("仅移除当前图库"));
    confirm.mockRestore();
  });
});

describe("session and single-photo marking", () => {
  it("does not replace an unopened session after an unrelated interaction", async () => {
    let finishOpen!: (result: sessionApi.OpenPhotoSession) => void;
    vi.spyOn(sessionApi, "openPersistentPhotoSession").mockImplementation(() =>
      new Promise((resolve) => { finishOpen = resolve; }),
    );
    const save = vi.spyOn(sessionApi, "savePersistentPhotoSession");
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    const user = userEvent.setup();
    render(<App />);
    await screen.findByRole("button", { name: "选择 晚霞.png" });
    await user.click(screen.getByRole("button", { name: "打开设置" }));
    await act(async () => finishOpen({
      session: {
        version: 1, catalogId: "browser-local-catalog",
        root: { kind: "source", identityKey: library.sourceIdentityKey },
        query: createAssetQueryV1(library.id), viewMode: "grid",
        activeAssetId: asset.id, selectedAssetIds: [asset.id], gridScrollTop: 0,
      },
      writerToken: "browser", recovered: false, warning: null,
    }));
    expect(save).not.toHaveBeenCalled();
  });

  it("keeps browsing responsive while opening a session and never applies a late restore over user selection", async () => {
    let finishOpen!: (result: sessionApi.OpenPhotoSession) => void;
    vi.spyOn(sessionApi, "openPersistentPhotoSession").mockImplementation(() =>
      new Promise((resolve) => { finishOpen = resolve; }),
    );
    const save = vi.spyOn(sessionApi, "savePersistentPhotoSession");
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset, secondAsset], total: 2, page: 1, pageSize: 200 });
    const user = userEvent.setup();
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "选择 晚霞.png" }));
    expect(save).not.toHaveBeenCalled();
    await act(async () => finishOpen({
      session: {
        version: 1, catalogId: "browser-local-catalog",
        root: { kind: "source", identityKey: library.sourceIdentityKey },
        query: createAssetQueryV1(library.id), viewMode: "grid",
        activeAssetId: secondAsset.id, selectedAssetIds: [secondAsset.id], gridScrollTop: 0,
      },
      writerToken: "browser", recovered: false, warning: null,
    }));
    await waitFor(() => expect(save).toHaveBeenCalledWith(
      expect.objectContaining({ selectedAssetIds: [asset.id] }), "browser", expect.any(Number),
    ));
    expect(screen.getByRole("button", { name: "取消选择 晚霞.png" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "选择 海边.png" })).toBeInTheDocument();
  });

  it("reports session save failures without interrupting browsing", async () => {
    vi.spyOn(sessionApi, "savePersistentPhotoSession").mockRejectedValue(new Error("disk full"));
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);
    expect(await screen.findByText(/无法保存当前会话：disk full/)).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: "选择 晚霞.png" })).toBeInTheDocument();
  });

  it("restores a deep grid position and opens the matching photo in single view", async () => {
    writePhotoSession({
      version: 1,
      catalogId: "browser-local-catalog",
      root: { kind: "source", identityKey: library.sourceIdentityKey },
      query: createAssetQueryV1(library.id, 120),
      viewMode: "grid",
      activeAssetId: thirdAsset.id,
      selectedAssetIds: [],
      gridScrollTop: 8123,
    });
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssetPosition.mockResolvedValue(240);
    api.fetchAssetMembership.mockResolvedValue(thirdAsset);
    api.fetchAssets.mockImplementation(({ page, pageSize }: { page: number; pageSize: number }) =>
      Promise.resolve({ items: page === 3 ? [thirdAsset] : [asset, secondAsset], total: 241, page, pageSize }),
    );
    const user = userEvent.setup();
    render(<App />);

    await waitFor(() => expect(document.querySelector(".grid-workspace-results")).toHaveProperty("scrollTop", 8123));
    await waitFor(() => expect(api.fetchAssetMembership).toHaveBeenCalledWith(expect.anything(), thirdAsset.id));
    await user.click(screen.getByRole("button", { name: "单图预览" }));
    await waitFor(() => expect(document.querySelector(".single-workspace img")).toHaveAttribute("alt", thirdAsset.fileName));
    await waitFor(() => expect(api.fetchAssets).toHaveBeenCalledWith(expect.objectContaining({ page: 3 })));
  });

  it("restores only selected photos belonging to the saved catalog and source", async () => {
    writePhotoSession({
      version: 1,
      catalogId: "browser-local-catalog",
      root: { kind: "source", identityKey: library.sourceIdentityKey },
      query: createAssetQueryV1(library.id, 200),
      viewMode: "grid",
      activeAssetId: asset.id,
      selectedAssetIds: [asset.id, 90001],
      gridScrollTop: 0,
    });
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset, secondAsset], total: 2, page: 1, pageSize: 200 });
    api.fetchMatchingAssetIds.mockResolvedValue([asset.id, secondAsset.id]);
    api.fetchAssetPosition.mockResolvedValue(0);
    render(<App />);

    expect(await screen.findByRole("button", { name: "取消选择 晚霞.png" })).toHaveAttribute("aria-pressed", "true");
    expect(await screen.findByText(/有 1 张已选照片无法在当前图库找到/)).toBeInTheDocument();
    expect(api.fetchMatchingAssetIds).toHaveBeenCalledWith(expect.objectContaining({ libraryId: library.id }));
  });

  it("does not restore or overwrite a session from another catalog", async () => {
    const saved = {
      version: 1 as const,
      catalogId: "other-catalog",
      root: { kind: "source" as const, identityKey: library.sourceIdentityKey },
      query: createAssetQueryV1(library.id, 200),
      viewMode: "grid" as const,
      activeAssetId: asset.id,
      selectedAssetIds: [asset.id],
      gridScrollTop: 0,
    };
    writePhotoSession(saved);
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset], total: 1, page: 1, pageSize: 200 });
    render(<App />);

    expect(await screen.findByRole("button", { name: "选择 晚霞.png" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "取消选择 晚霞.png" })).toBeNull();
    expect(JSON.parse(window.localStorage.getItem(SESSION_STORAGE_KEY)!)).toEqual(saved);
    expect(api.fetchMatchingAssetIds).not.toHaveBeenCalled();
  });

  it("advances after a successful single-photo mark and stays on the last photo", async () => {
    window.localStorage.setItem("photo-organizer-settings", JSON.stringify({ autoAdvanceAfterMark: true }));
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset, secondAsset], total: 2, page: 1, pageSize: 200 });
    const user = userEvent.setup();
    render(<App />);
    await user.click(await screen.findByRole("button", { name: asset.fileName }));
    await user.click(screen.getByRole("button", { name: "单图预览" }));
    const details = await screen.findByRole("complementary", { name: "图片详情" });
    await user.click(within(details).getByRole("button", { name: "3 星" }));
    await waitFor(() => expect(api.updateAssetRating).toHaveBeenCalledWith(asset.id, 3));
    await waitFor(() => expect(document.querySelector(".single-workspace img")).toHaveAttribute("alt", secondAsset.fileName));
    await user.click(within(screen.getByRole("complementary", { name: "图片详情" })).getByRole("button", { name: "4 星" }));
    await waitFor(() => expect(api.updateAssetRating).toHaveBeenCalledWith(secondAsset.id, 4));
    expect(document.querySelector(".single-workspace img")).toHaveAttribute("alt", secondAsset.fileName);
  });

  it("keeps the latest mark and does not advance when the mark is cleared", async () => {
    window.localStorage.setItem("photo-organizer-settings", JSON.stringify({ autoAdvanceAfterMark: true }));
    let finishFirst!: () => void;
    api.updateAssetRating.mockImplementationOnce(() => new Promise((resolve) => {
      finishFirst = () => resolve(null);
    }));
    api.fetchLibraries.mockResolvedValue([library]);
    api.fetchAssets.mockResolvedValue({ items: [asset, secondAsset], total: 2, page: 1, pageSize: 200 });
    const user = userEvent.setup();
    render(<App />);
    await user.click(await screen.findByRole("button", { name: asset.fileName }));
    await user.click(screen.getByRole("button", { name: "单图预览" }));
    const details = await screen.findByRole("complementary", { name: "图片详情" });
    await user.click(within(details).getByRole("button", { name: "3 星" }));
    await waitFor(() => expect(api.updateAssetRating).toHaveBeenCalledWith(asset.id, 3));
    await user.click(within(details).getByRole("button", { name: "3 星" }));
    await act(async () => finishFirst());
    await waitFor(() => expect(api.updateAssetRating).toHaveBeenLastCalledWith(asset.id, 0));
    expect(document.querySelector(".single-workspace img")).toHaveAttribute("alt", asset.fileName);
  });
});
