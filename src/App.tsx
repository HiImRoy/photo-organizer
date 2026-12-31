import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties } from "react";

import {
  addAssetsToCollections,
  applyBatchRating,
  cancelLibraryScan,
  cancelSemanticAnalysis,
  assignAssetToLibrary,
  batchUpdateClassification,
  chooseLibraryFolder,
  chooseRelinkFolder,
  createCollection,
  deleteCollection,
  fetchAssetMembership,
  fetchAssetNeighbor,
  fetchAssetPosition,
  fetchAssetDetail,
  fetchBrowseNodes,
  fetchClassificationRegistry,
  fetchCollections,
  fetchFavoriteAssetIds,
  fetchGpuCapabilities,
  fetchLibraries,
  fetchMatchingAssetIds,
  fetchSemanticCatalog,
  fetchSemanticGroups,
  fetchSemanticProgress,
  fetchSemanticStatus,
  fetchSubjectStatus,
  isDesktopRuntime,
  moveAssetsBetweenCollections,
  moveCollection,
  openLibraryInExplorer,
  pauseSemanticAnalysis,
  prepareSemanticModel,
  prepareSubjectModel,
  reanalyzeAsset,
  relinkLibrary,
  removeAssetsFromCollection,
  removeLibrary,
  renameCollection,
  rescanLibrary as requestLibraryRescan,
  resumeSemanticAnalysis,
  setLibraryParent,
  startLibraryScan,
  startSemanticAnalysis,
  setAssetFavorite,
  updateClassificationOverride,
  updateAssetColorLabel as updateAssetColorLabelApi,
  updateAssetRating as updateAssetRatingApi,
  updateTagOverride,
  restoreAutoClassification,
  subscribeScanProgress,
  subscribeSemanticStatus,
  subscribeSemanticProgress,
  subscribeSubjectStatus,
  waitForCatalogReady,
} from "./api";
import {
  classificationValueLabel,
  primaryCategoryOptions,
  SATURATION_OPTIONS,
  TONE_OPTIONS,
  type ClassificationValueKind,
} from "./classificationLabels";
import { AnalysisStatusFilterBar } from "./components/AnalysisStatusFilterBar";
import { ColorSwatches } from "./components/ColorSwatches";
import {
  CollectionActionDialog,
  type CollectionDialogRequest,
  type CollectionDialogSubmission,
} from "./components/CollectionActionDialog";
import { DetailPanel } from "./components/DetailPanel";
import { GroupedAssetGrid } from "./components/GroupedAssetGrid";
import { VirtualAssetGrid, type GridSelectionModifiers } from "./components/VirtualAssetGrid";
import { GridScrollHint } from "./components/GridScrollHint";
import { FilmstripScrollHint } from "./components/FilmstripScrollHint";
import { ManualMarkFilterBar } from "./components/ManualMarkFilterBar";
import { RatingBadge } from "./components/RatingBadge";
import { CopyExportWorkspace } from "./components/CopyExportWorkspace";
import {
  CheckIcon,
  BooksIcon,
  FilterIcon,
  FolderIcon,
  GridIcon,
  HomeIcon,
  ImportIcon,
  LibraryIcon,
  PlayIcon,
  MoonIcon,
  SearchIcon,
  SettingsIcon,
  SingleImageIcon,
  SortIcon,
  SunIcon,
} from "./components/Icons";
import { BackgroundTaskStatus } from "./components/BackgroundTaskStatus";
import { SettingsDialog } from "./components/SettingsDialog";
import { Sidebar } from "./components/Sidebar";
import { Thumbnail } from "./components/Thumbnail";
import { WorkflowWorkspace, type WorkflowTool } from "./components/WorkflowWorkspace";
import { usePreviewController, type PreviewController } from "./components/usePreviewController";
import "./styles/galleryToolbar.css";
import "./components/SelectionScope.css";
import { colorHueFilterSummary } from "./colorFilter";
import { assetCardContextFor } from "./assetCardContext";
import { assetContextActionIds, clampContextMenuPoint } from "./assetContextMenu";
import { requestAssetPage } from "./assetPageRequests";
import { CAPTURE_METADATA_FIELD_LABELS, captureMetadataValueLabel } from "./captureMetadata";
import { formatDate } from "./format";
import { userErrorText } from "./userError";
import { useSelectionVisibility } from "./useSelectionVisibility";
import { getCatalogId } from "./backupApi";
import {
  openPersistentPhotoSession,
  savePersistentPhotoSession,
  type PhotoSession,
  type SessionRoot,
} from "./session";
import { applySavedFilter } from "./savedFilters";
import { SavedFiltersDialog } from "./components/SavedFiltersDialog";
import {
  DEFAULT_APP_SETTINGS,
  effectiveAnalysisBatchSize,
  preferredAnalysisBackend,
  normalizeAppSettings,
  persistAppSettings,
  readAppSettings,
  shortcutMatches,
  type AppSettings,
  type AppThemeMode,
} from "./settings";
import {
  assetQueryFromV1,
  createAssetQueryV1,
  describeAssetScopeV1,
  normalizeAssetQueryV1,
  stableAssetIds,
  updateAssetQueryBrowseRoot,
  updateAssetQueryFilter,
  updateAssetQueryLibrary,
  updateAssetQueryPage,
} from "./query";
import {
  CAPTURE_METADATA_FIELDS,
  emptyAssetFilter,
  normalizeCaptureMetadataFilter,
  SORT_COLOR_CATEGORIES,
  MANUAL_COLOR_LABEL_OPTIONS,
  type AssetGroupBy,
  type AssetFilter,
  type AssetListItem,
  type AssetQuery,
  type AssetQueryV1,
  type AssetScopeInputV1,
  type BrowseNode,
  type ClassificationFieldDescriptor,
  type CollectionSummary,
  type GpuCapabilities,
  type LibrarySummary,
  type LibraryRelinkProgress,
  type ManualColorLabel,
  type ScanProgress,
  type SemanticGroupSummary,
  type SemanticLabelDescriptor,
  type SemanticProgress,
  type SemanticRuntimeStatus,
  type SubjectRuntimeStatus,
  type SortDirection,
  type SortColor,
  type SortField,
  type ViewMode,
} from "./types";

const PAGE_SIZE = 120;
const PREVIEW_STRIP_OVERSCAN = 2;
const PREVIEW_STRIP_MAX_RADIUS = Math.floor((PAGE_SIZE - 1) / 2);

function previewStripRadius(viewport: { width: number; pitch: number }) {
  if (viewport.width <= 0 || viewport.pitch <= 0) return PREVIEW_STRIP_OVERSCAN + 1;
  const visibleTiles = Math.max(1, Math.ceil(viewport.width / viewport.pitch));
  return Math.min(PREVIEW_STRIP_MAX_RADIUS, Math.ceil(visibleTiles / 2) + PREVIEW_STRIP_OVERSCAN);
}
const FULL_SELECTION_PAGE_SIZE = 500;
const TEXT_SEARCH_DEBOUNCE_MS = 250;
const IMPORT_REFRESH_INTERVAL_MS = 750;
const DEFAULT_LEFT_PANEL_WIDTH = 270;
const DEFAULT_RIGHT_PANEL_WIDTH = 320;
const LEFT_PANEL_MIN_WIDTH = 218;
const LEFT_PANEL_MAX_WIDTH = 420;
const RIGHT_PANEL_MIN_WIDTH = 256;
const RIGHT_PANEL_MAX_WIDTH = 460;
const WORKFLOW_HEIGHT_DEFAULT = 360;
const WORKFLOW_HEIGHT_MIN = 250;
const WORKFLOW_HEIGHT_MAX = 640;
const WORKFLOW_HEIGHT_STEP = 16;
const TOPIC_MODEL_ID = "siglip2-base";
const GRID_COLUMNS_MIN = 2;
const GRID_COLUMNS_MAX = 12;
const GRID_COLUMNS_STEP = 2;

function isTerminalScanStatus(status: ScanProgress["status"]) {
  return ["completed", "cancelled", "failed"].includes(status);
}

function isTerminalSemanticStatus(status: SemanticProgress["status"]) {
  return ["completed", "cancelled", "failed"].includes(status);
}

const GROUP_BY_OPTIONS: Array<{ value: AssetGroupBy; label: string }> = [
  { value: "none", label: "不分组" },
  { value: "primary_category", label: "拍摄题材" },
  { value: "auxiliary_tag", label: "主体标签" },
  { value: "tone", label: "影调" },
  { value: "saturation_level", label: "饱和度级别" },
  { value: "dominant_color", label: "主色" },
  { value: "rating", label: "评分" },
];

const INTERACTIVE_KEYBOARD_TARGET_SELECTOR = [
  "button",
  "input",
  "textarea",
  "select",
  "option",
  "summary",
  "label",
  "a[href]",
  "[contenteditable]",
  '[tabindex]:not([tabindex="-1"])',
  '[role="button"]',
  '[role="link"]',
  '[role="tab"]',
  '[role="checkbox"]',
  '[role="radio"]',
  '[role="switch"]',
  '[role="slider"]',
  '[role="combobox"]',
  '[role="listbox"]',
  '[role="option"]',
  '[role="menuitem"]',
].join(", ");

function isInteractiveKeyboardTarget(target: EventTarget | null) {
  if (!(target instanceof Element)) return false;
  if (target instanceof HTMLElement && target.isContentEditable) return true;
  return (
    target.matches(INTERACTIVE_KEYBOARD_TARGET_SELECTOR) ||
    target.closest(INTERACTIVE_KEYBOARD_TARGET_SELECTOR) !== null
  );
}

function isGalleryKeyboardTarget(target: EventTarget | null) {
  return target instanceof Element && target.closest(".asset-card, .filmstrip button") !== null;
}

function topicModelIdFromStatus(status: SemanticRuntimeStatus | null): string | null {
  const name = status?.topicModel?.name ?? status?.model?.name;
  if (!name) return null;
  if (name === "SigLIP2-SO400M-Patch14-384") return "siglip2-so400m-patch14-384";
  if (name === "SigLIP2-Base-Patch16-224") return "siglip2-base";
  return null;
}

function modelRuntimeNotice(
  label: string,
  status: SemanticRuntimeStatus | SubjectRuntimeStatus | null,
  statusReadError: string | null,
  preparationError: string | null,
) {
  if (preparationError) return `${label}准备失败：${preparationError}`;
  if (statusReadError) return `${label}状态读取失败：${statusReadError}`;
  if (!status) return `${label}状态检查中`;
  if (status.status === "ready" || (label === "主体模型" && status.status === "partial")) {
    return null;
  }
  if (status.status === "loading") return `${label}准备中`;
  if (status.status === "error") return `${label}准备失败：${status.message}`;
  if (status.status === "runtime_unavailable") {
    return `${label}运行时不可用：${status.message}`;
  }
  if (status.status === "model_unavailable") return `${label}尚未就绪：${status.message}`;
  return `${label}状态：${status.message || status.status}`;
}

function modelRuntimeCanRetry(
  status: SemanticRuntimeStatus | SubjectRuntimeStatus | null,
  statusReadError: string | null,
  preparationError: string | null,
) {
  return (
    statusReadError !== null ||
    preparationError !== null ||
    status?.status === "error" ||
    status?.status === "model_unavailable" ||
    status?.status === "runtime_unavailable"
  );
}

function readThemeMode(): AppThemeMode {
  if (typeof window === "undefined") return "dark";
  try {
    return window.localStorage.getItem("photo-organizer-theme") === "light" ? "light" : "dark";
  } catch {
    return "dark";
  }
}

type SelectionModifiers = {
  ctrlKey?: boolean;
  metaKey?: boolean;
  shiftKey?: boolean;
  resultIndex?: number;
};

type PreviewStripEntry = {
  asset: AssetListItem;
  position: number;
  resultIndex: number | null;
};

type PreviewStripWindowOptions = {
  windowPosition?: number;
  preserveCurrentPosition?: boolean;
};

type PreviewStripDirection = "next" | "previous";

type AssetPointerDragState = {
  assetIds: number[];
  pointerId: number;
  startX: number;
  startY: number;
  active: boolean;
};

type AssetActionScope = {
  asset: AssetListItem;
  assetIds: number[];
};

type AssetContextMenuState = AssetActionScope & {
  point: { x: number; y: number };
  trigger: HTMLButtonElement;
  wasSelected: boolean;
};

type ValueUpdater<T> = T | ((current: T) => T);

function descendantLibraries(parentLibraryId: number, libraries: LibrarySummary[]) {
  const childrenByParent = new Map<number, LibrarySummary[]>();
  for (const library of libraries) {
    if (library.parentLibraryId === null) continue;
    const children = childrenByParent.get(library.parentLibraryId) ?? [];
    children.push(library);
    childrenByParent.set(library.parentLibraryId, children);
  }

  const descendants: LibrarySummary[] = [];
  const visited = new Set<number>();
  const visit = (libraryId: number) => {
    for (const child of childrenByParent.get(libraryId) ?? []) {
      if (visited.has(child.id)) continue;
      visited.add(child.id);
      descendants.push(child);
      visit(child.id);
    }
  };
  visit(parentLibraryId);
  return descendants;
}

const sortLabels: Record<SortField, string> = {
  capture_time: "拍摄时间",
  file_name: "文件名",
  modified_time: "修改时间",
  focal_length: "焦距",
  aperture: "光圈",
  iso: "ISO",
  saturation: "饱和度",
  contrast: "对比度",
  brightness: "亮度",
  rating: "星级",
  color_saturation: "颜色饱和度",
  color_area: "颜色面积",
};

const sortColorLabels: Record<SortColor, string> = {
  red: "红色",
  orange: "橙色",
  yellow: "黄色",
  green: "绿色",
  cyan: "青色",
  blue: "蓝色",
  purple: "紫色",
};

function isColorSortField(sort: SortField): sort is "color_saturation" | "color_area" {
  return sort === "color_saturation" || sort === "color_area";
}

const visualOrganizationMode =
  import.meta.env.DEV &&
  (new URLSearchParams(window.location.search).get("visual-fixture") === "organization" ||
    new URLSearchParams(window.location.search).get("organization") === "1");

export default function App() {
  const [catalogId, setCatalogId] = useState<string | null>(null);
  const [sessionReady, setSessionReady] = useState(false);
  const [savedFiltersOpen, setSavedFiltersOpen] = useState(false);
  const sessionWriteAllowedRef = useRef(false);
  const sessionWriterTokenRef = useRef<string | null>(null);
  const sessionRevisionRef = useRef(0);
  const sessionInteractedRef = useRef(false);
  const sessionScrollTopRef = useRef(0);
  const pendingSessionScrollRef = useRef<number | null>(null);
  const pendingSessionPositionRef = useRef<{ id: number; position: number } | null>(null);
  const sessionSnapshotRef = useRef<PhotoSession | null>(null);
  const sessionScrollTimerRef = useRef<number | null>(null);
  const sessionStorageWarningRef = useRef(false);
  const sessionScrollScopeRef = useRef<string | null>(null);
  const markNavigationRevisionRef = useRef(0);
  const markAdvanceRef = useRef<(
    id: number, revision: number, queryKey: string, next: AssetListItem | null, nextIndex?: number
  ) => void>(() => {});
  const selectedAssetIdsRef = useRef<number[]>([]);
  const workspaceModeRef = useRef<"library" | "organization">("library");
  const workflowToolRef = useRef<WorkflowTool | null>(null);
  const [libraries, setLibraries] = useState<LibrarySummary[]>([]);
  const [assetQuery, setAssetQuery] = useState<AssetQueryV1>(() =>
    createAssetQueryV1(null, PAGE_SIZE),
  );
  const [allSourceActive, setAllSourceActive] = useState(false);
  const allSourceActiveRef = useRef(allSourceActive);
  allSourceActiveRef.current = allSourceActive;
  const currentLibraryId = assetQuery.libraryId;
  const { filter, sort, sortColor, direction } = assetQuery;
  const selectionQueryKey = JSON.stringify({
    libraryId: assetQuery.libraryId,
    filter: assetQuery.filter,
    sort: assetQuery.sort,
    sortColor: assetQuery.sortColor,
    direction: assetQuery.direction,
  });
  const selectionMembershipKey = JSON.stringify({
    libraryId: assetQuery.libraryId,
    filter: assetQuery.filter,
  });
  const previousSelectionQueryStateRef = useRef({ selectionQueryKey, selectionMembershipKey });
  const [searchPending, setSearchPending] = useState(false);
  const browseRootActive =
    allSourceActive ||
    currentLibraryId !== null ||
    filter.favoriteOnly ||
    filter.collectionId !== null;
  const fullAssetQuery = useMemo(
    () => assetQueryFromV1({ ...assetQuery, page: 1, pageSize: PAGE_SIZE }),
    [assetQuery],
  );
  const fullAssetQueryKey = JSON.stringify(fullAssetQuery);
  const [assets, setAssets] = useState<AssetListItem[]>([]);
  const [assetTotal, setAssetTotal] = useState(0);
  const [assetsPageQueryKey, setAssetsPageQueryKey] = useState<string | null>(null);
  const [assetOverrides, setAssetOverrides] = useState<Map<number, Partial<AssetListItem>>>(
    () => new Map(),
  );
  const currentAssetPageReady = browseRootActive && assetsPageQueryKey === fullAssetQueryKey;
  const currentAssets = currentAssetPageReady ? assets : [];
  const currentAssetTotal = currentAssetPageReady ? assetTotal : 0;
  const [, setHasMoreAssets] = useState(false);
  const [loadingMoreAssets, setLoadingMoreAssets] = useState(false);
  const [semanticGroups, setSemanticGroups] = useState<SemanticGroupSummary[]>([]);
  const [semanticCatalog, setSemanticCatalog] = useState<SemanticLabelDescriptor[]>([]);
  const [groupBy, setGroupBy] = useState<AssetGroupBy>("none");
  const groupByRef = useRef(groupBy);
  groupByRef.current = groupBy;
  const assetTotalRef = useRef(assetTotal);
  assetTotalRef.current = assetTotal;
  const [classificationRegistry, setClassificationRegistry] = useState<
    ClassificationFieldDescriptor[]
  >([]);
  const [activeAssetId, setActiveAssetId] = useState<number | null>(null);
  const [activeAssetSnapshot, setActiveAssetSnapshot] = useState<AssetListItem | null>(null);
  const [detailAsset, setDetailAsset] = useState<AssetListItem | null>(null);
  const [selectionAnchorId, setSelectionAnchorIdState] = useState<number | null>(null);
  const selectionAnchorIndexRef = useRef<{ id: number; index: number } | null>(null);
  const setSelectionAnchorId = useCallback((id: number | null, resultIndex?: number) => {
    setSelectionAnchorIdState(id);
    selectionAnchorIndexRef.current =
      id !== null && resultIndex !== undefined ? { id, index: resultIndex } : null;
  }, []);
  const [filterPopoverOpen, setFilterPopoverOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [appSettings, setAppSettings] = useState<AppSettings>(readAppSettings);
  const [viewMode, setViewMode] = useState<ViewMode>(appSettings.startupView);
  const [themeMode, setThemeMode] = useState<AppThemeMode>(readThemeMode);
  const [leftPanelWidth, setLeftPanelWidth] = useState(DEFAULT_LEFT_PANEL_WIDTH);
  const [rightPanelWidth, setRightPanelWidth] = useState(DEFAULT_RIGHT_PANEL_WIDTH);
  const [sidebarLibraryRatio, setSidebarLibraryRatio] = useState<number | null>(null);
  const [gridColumns, setGridColumns] = useState(appSettings.defaultGridColumns);

  const [workflowPanelHeight, setWorkflowPanelHeight] = useState(WORKFLOW_HEIGHT_DEFAULT);
  const [loading, setLoading] = useState(true);
  const [catalogReady, setCatalogReady] = useState(() => !isDesktopRuntime());
  const [catalogStartupError, setCatalogStartupError] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [scanProgress, setScanProgress] = useState<ScanProgress | null>(null);
  const [semanticProgress, setSemanticProgress] = useState<SemanticProgress | null>(null);
  const [cancellingScan, setCancellingScan] = useState(false);
  const [semanticControlBusy, setSemanticControlBusy] = useState(false);
  const [semanticStatus, setSemanticStatus] = useState<SemanticRuntimeStatus | null>(null);
  const [semanticStatusReadError, setSemanticStatusReadError] = useState<string | null>(null);
  const [semanticPreparationError, setSemanticPreparationError] = useState<string | null>(null);
  const [gpuCapabilities, setGpuCapabilities] = useState<GpuCapabilities | null>(null);
  const [subjectStatus, setSubjectStatus] = useState<SubjectRuntimeStatus | null>(null);
  const [subjectStatusReadError, setSubjectStatusReadError] = useState<string | null>(null);
  const [subjectPreparationError, setSubjectPreparationError] = useState<string | null>(null);
  const [analysisActionBusy, setAnalysisActionBusy] = useState(false);
  const [reanalyzeLibraryRequest, setReanalyzeLibraryRequest] = useState<LibrarySummary | null>(
    null,
  );
  const closeReanalyzeLibraryDialog = useCallback(() => setReanalyzeLibraryRequest(null), []);
  const [relinkRequest, setRelinkRequest] = useState<{
    library: LibrarySummary;
    path: string;
  } | null>(null);
  const [relinkBusy, setRelinkBusy] = useState(false);
  const [relinkError, setRelinkError] = useState<string | null>(null);
  const [relinkProgress, setRelinkProgress] = useState<LibraryRelinkProgress | null>(null);
  const relinkBusyRef = useRef(false);
  const closeRelinkDialog = useCallback(() => {
    if (relinkBusyRef.current) return;
    setRelinkRequest(null);
    setRelinkError(null);
  }, []);
  const [refreshKey, setRefreshKey] = useState(0);
  const previewStripScopeKey = JSON.stringify([selectionQueryKey, refreshKey]);
  const [previewStripViewport, setPreviewStripViewport] = useState({ width: 0, pitch: 97 });
  const [previewStripState, setPreviewStripState] = useState<{
    scopeKey: string;
    entries: PreviewStripEntry[];
  }>(() => ({ scopeKey: previewStripScopeKey, entries: [] }));
  const previewStripEntries = useMemo(
    () => (previewStripState.scopeKey === previewStripScopeKey ? previewStripState.entries : []),
    [previewStripScopeKey, previewStripState],
  );
  // The filmstrip keeps its own window of assets, so a rating / colour-label
  // change has to be merged in here as well. Otherwise the tiles keep showing
  // the marks they were fetched with while the detail panel already moved on.
  const previewStripEntriesWithMarks = useMemo(() => {
    if (assetOverrides.size === 0) return previewStripEntries;
    return previewStripEntries.map((entry) => {
      const override = assetOverrides.get(entry.asset.id);
      return override ? { ...entry, asset: { ...entry.asset, ...override } } : entry;
    });
  }, [assetOverrides, previewStripEntries]);
  // The scrub bubble reads exactly like the grid's scroll bubble — the sort key
  // context line ("拍摄时间：2026/08/06") — so one photo is described the same
  // way in both views.
  const previewStripHintLabels = useMemo(() => {
    const query = assetQueryFromV1({ ...assetQuery, page: 1, pageSize: PAGE_SIZE });
    const labels = new Map<number, string>();
    for (const entry of previewStripEntriesWithMarks) {
      const context = assetCardContextFor(entry.asset, query);
      labels.set(entry.asset.id, context?.title || context?.text || entry.asset.fileName);
    }
    return labels;
  }, [assetQuery, previewStripEntriesWithMarks]);
  const [workspaceMode, setWorkspaceMode] = useState<"library" | "organization">(
    visualOrganizationMode ? "organization" : "library",
  );
  const [workflowTool, setWorkflowTool] = useState<WorkflowTool | null>(null);
  const gridViewportKey = `${groupBy}:${fullAssetQueryKey}`;
  const [collections, setCollections] = useState<CollectionSummary[]>([]);
  const [collectionDialogRequest, setCollectionDialogRequest] =
    useState<CollectionDialogRequest | null>(null);
  const [collectionOperationBusy, setCollectionOperationBusy] = useState(false);
  const [browseNodes, setBrowseNodes] = useState<BrowseNode[]>([]);
  const [favoriteAssetIds, setFavoriteAssetIds] = useState<Set<number>>(new Set());
  const [selectedAssetIds, setSelectedAssetIds] = useState<number[]>([]);
  const selectionVisibility = useSelectionVisibility(
    assetQuery,
    JSON.stringify([selectionMembershipKey, refreshKey]),
    selectedAssetIds,
  );
  const scopedSelectedIds = selectionVisibility.targetIds;
  const [ratingConfirmation, setRatingConfirmation] = useState<
    (({ rating: number } | { delta: 1 | -1 }) & { ids: number[]; includesHidden: boolean }) | null
  >(null);
  useEffect(() => setRatingConfirmation(null), [selectionMembershipKey, refreshKey]);
  const [assetContextMenu, setAssetContextMenu] = useState<AssetContextMenuState | null>(null);
  const [batchEditorAssetIds, setBatchEditorAssetIds] = useState<number[] | null>(null);
  const [workflowAssetScope, setWorkflowAssetScope] = useState<AssetActionScope | null>(null);
  const [selectingAllMatches, setSelectingAllMatches] = useState(false);
  const [pendingImportPath, setPendingImportPath] = useState<string | null>(null);
  const [includeImportSubfolders, setIncludeImportSubfolders] = useState(false);
  const [includeImportSubfolderImages, setIncludeImportSubfolderImages] = useState(true);
  const [assetDropTargetLibraryId, setAssetDropTargetLibraryId] = useState<number | null>(null);
  const [virtualGridScrollTargetIndex, setVirtualGridScrollTargetIndex] = useState<number | null>(
    null,
  );
  const [locateNotice, setLocateNotice] = useState<string | null>(null);
  const locateNoticeTimerRef = useRef<number | null>(null);
  const pendingLocatePositionRef = useRef<number | null | undefined>(undefined);
  const [batchEditorOpen, setBatchEditorOpen] = useState(false);
  const batchEditorAssetIdsRef = useRef<number[] | null>(null);
  batchEditorAssetIdsRef.current = batchEditorAssetIds;
  const [batchField, setBatchField] = useState("primary_category");
  const [batchValue, setBatchValue] = useState<string[]>([]);
  const refreshTimerRef = useRef<number | null>(null);
  const filterPopoverRef = useRef<HTMLDivElement | null>(null);
  const assetContextMenuRef = useRef<HTMLDivElement | null>(null);
  const gridResultsRef = useRef<HTMLDivElement | null>(null);
  const gridViewportSnapshotRef = useRef<{ key: string; scrollTop: number } | null>(null);
  const scanProgressRef = useRef<ScanProgress | null>(null);
  const scanTaskIdRef = useRef<string | null>(null);
  const scanTerminalTaskIdRef = useRef<string | null>(null);
  const retiredScanTaskIdsRef = useRef(new Set<string>());
  const scanControlTokenRef = useRef(0);
  const scanCancelRequestRef = useRef<{ taskId: string; token: number } | null>(null);
  const semanticProgressRef = useRef<SemanticProgress | null>(null);
  const semanticJobIdRef = useRef<string | null>(null);
  const semanticTerminalJobIdRef = useRef<string | null>(null);
  const retiredSemanticJobIdsRef = useRef(new Set<string>());
  const semanticControlTokenRef = useRef(0);
  const semanticControlRequestRef = useRef<{ jobId: string; token: number } | null>(null);
  const semanticProgressRevisionRef = useRef(0);
  const semanticStatusRef = useRef<SemanticRuntimeStatus | null>(null);
  const semanticStatusRevisionRef = useRef(0);
  const subjectStatusRef = useRef<SubjectRuntimeStatus | null>(null);
  const subjectStatusRevisionRef = useRef(0);
  const analysisActionBusyRef = useRef(false);
  const appSettingsRef = useRef(appSettings);
  const gpuCapabilitiesRef = useRef(gpuCapabilities);
  appSettingsRef.current = appSettings;
  gpuCapabilitiesRef.current = gpuCapabilities;

  function updateAppSettings(nextSettings: AppSettings) {
    appSettingsRef.current = nextSettings;
    setAppSettings(nextSettings);
  }

  const reportGpuFallback = useCallback((message: string) => {
    const current = gpuCapabilitiesRef.current;
    if (!current || current.directml.state !== "ready") return;
    const next = {
      ...current,
      directml: { ...current.directml, state: "error", message },
    };
    gpuCapabilitiesRef.current = next;
    setGpuCapabilities(next);
  }, []);

  const aiSearchTriggerRef = useRef<HTMLButtonElement | null>(null);
  const assetsRef = useRef<AssetListItem[]>([]);
  const previewStripEntriesRef = useRef<PreviewStripEntry[]>([]);
  const previewStripPagesRef = useRef(new Map<string, Map<number, PreviewStripEntry[]>>());
  const previewStripViewportRef = useRef(previewStripViewport);
  previewStripViewportRef.current = previewStripViewport;
  const previewWindowGenerationRef = useRef(0);
  const previewNavigationGenerationRef = useRef(0);
  const currentPreviewPositionRef = useRef<number | null>(null);
  const assetQueryRef = useRef(assetQuery);
  const activeAssetIdRef = useRef(activeAssetId);
  const activeAssetIndexRef = useRef<number | null>(null);
  const selectionQueryKeyRef = useRef(selectionQueryKey);
  const refreshKeyRef = useRef(refreshKey);
  const viewModeRef = useRef(viewMode);
  // The mark shortcuts read these from a keydown handler, so they need a
  // render-mirrored ref instead of the state value captured by the closure.
  const assetOverridesRef = useRef<ReadonlyMap<number, Partial<AssetListItem>>>(new Map());
  const detailAssetRef = useRef<AssetListItem | null>(null);
  const activeAssetSnapshotRef = useRef<AssetListItem | null>(null);
  const replacePreviewStripEntries = useCallback((entries: PreviewStripEntry[]) => {
    previewStripEntriesRef.current = entries;
    setPreviewStripState({
      scopeKey: JSON.stringify([selectionQueryKeyRef.current, refreshKeyRef.current]),
      entries,
    });
  }, []);
  const updatePreviewStripViewport = useCallback((next: { width: number; pitch: number }) => {
    previewStripViewportRef.current = next;
    setPreviewStripViewport((current) =>
      current.width === next.width && current.pitch === next.pitch ? current : next,
    );
  }, []);
  const fullSelectionRequestGenerationRef = useRef(0);
  const fullSelectionInFlightRef = useRef(false);
  const rangeSelectionGenerationRef = useRef(0);
  const assetLoadGenerationRef = useRef(0);
  const nextAssetPageRef = useRef(1);
  const hasMoreAssetsRef = useRef(false);
  const loadingMoreAssetsRef = useRef(false);
  const manualMarkRequestVersionRef = useRef(new Map<string, number>());
  const manualMarkQueueRef = useRef(new Map<string, Promise<unknown>>());
  const assetPointerDragRef = useRef<AssetPointerDragState | null>(null);
  const librariesRef = useRef(libraries);
  const assetAssignmentRef = useRef<(assetIds: number[], targetLibraryId: number) => void>(
    () => {},
  );
  const beginScanProgress = useCallback((progress: ScanProgress) => {
    if (scanProgressRef.current?.taskId === progress.taskId) return;
    if (retiredScanTaskIdsRef.current.has(progress.taskId)) return;
    if (scanTaskIdRef.current !== null) {
      retiredScanTaskIdsRef.current.add(scanTaskIdRef.current);
    }
    scanControlTokenRef.current += 1;
    scanCancelRequestRef.current = null;
    scanTaskIdRef.current = progress.taskId;
    scanTerminalTaskIdRef.current = null;
    scanProgressRef.current = progress;
    setCancellingScan(false);
    setScanProgress(progress);
  }, []);
  const acceptScanProgress = useCallback((progress: ScanProgress) => {
    const current = scanProgressRef.current;
    if (retiredScanTaskIdsRef.current.has(progress.taskId)) return false;
    const switchingTask =
      scanTaskIdRef.current !== null && scanTaskIdRef.current !== progress.taskId;
    if (
      (switchingTask && current !== null && !isTerminalScanStatus(current.status)) ||
      scanTerminalTaskIdRef.current === progress.taskId ||
      (current?.taskId === progress.taskId && isTerminalScanStatus(current.status))
    ) {
      return false;
    }
    if (switchingTask) {
      retiredScanTaskIdsRef.current.add(scanTaskIdRef.current as string);
      scanTerminalTaskIdRef.current = null;
    }
    scanTaskIdRef.current = progress.taskId;
    scanProgressRef.current = progress;
    if (isTerminalScanStatus(progress.status)) {
      scanTerminalTaskIdRef.current = progress.taskId;
      retiredScanTaskIdsRef.current.add(progress.taskId);
    }
    setScanProgress(progress);
    return true;
  }, []);
  const dismissScanProgress = useCallback(() => {
    scanCancelRequestRef.current = null;
    setCancellingScan(false);
    setScanProgress(null);
  }, []);
  const beginSemanticProgress = useCallback((progress: SemanticProgress) => {
    if (semanticProgressRef.current?.jobId === progress.jobId) return;
    if (retiredSemanticJobIdsRef.current.has(progress.jobId)) return;
    if (semanticJobIdRef.current !== null) {
      retiredSemanticJobIdsRef.current.add(semanticJobIdRef.current);
    }
    semanticControlTokenRef.current += 1;
    semanticControlRequestRef.current = null;
    setSemanticControlBusy(false);
    semanticProgressRevisionRef.current += 1;
    semanticJobIdRef.current = progress.jobId;
    semanticTerminalJobIdRef.current = null;
    semanticProgressRef.current = progress;
    setSemanticProgress(progress);
  }, []);
  const acceptSemanticProgress = useCallback(
    (progress: SemanticProgress) => {
      const current = semanticProgressRef.current;
      if (retiredSemanticJobIdsRef.current.has(progress.jobId)) return false;
      const switchingJob =
        semanticJobIdRef.current !== null && semanticJobIdRef.current !== progress.jobId;
      if (
        (switchingJob && current !== null && !isTerminalSemanticStatus(current.status)) ||
        semanticTerminalJobIdRef.current === progress.jobId ||
        (current?.jobId === progress.jobId && isTerminalSemanticStatus(current.status))
      ) {
        return false;
      }
      if (switchingJob) {
        retiredSemanticJobIdsRef.current.add(semanticJobIdRef.current as string);
        semanticControlRequestRef.current = null;
        semanticControlTokenRef.current += 1;
        semanticTerminalJobIdRef.current = null;
        setSemanticControlBusy(false);
      }
      semanticJobIdRef.current = progress.jobId;
      semanticProgressRevisionRef.current += 1;
      semanticProgressRef.current = progress;
      if (isTerminalSemanticStatus(progress.status)) {
        semanticTerminalJobIdRef.current = progress.jobId;
        retiredSemanticJobIdsRef.current.add(progress.jobId);
      }
      setSemanticProgress(progress);
      if (
        progress.executionBackend === "cpu" &&
        semanticStatusRef.current?.selectedBackend === "direct_ml" &&
        appSettingsRef.current.gpuAccelerationEnabled
      ) {
        reportGpuFallback("DirectML 运行时不可用，当前分析已回退 CPU。");
      }
      return true;
    },
    [reportGpuFallback],
  );
  const closeSettingsDialog = useCallback(() => {
    setSettingsOpen(false);
  }, []);
  assetsRef.current = assets;
  assetQueryRef.current = assetQuery;
  activeAssetIdRef.current = activeAssetId;
  selectionQueryKeyRef.current = selectionQueryKey;
  refreshKeyRef.current = refreshKey;
  viewModeRef.current = viewMode;
  assetOverridesRef.current = assetOverrides;
  detailAssetRef.current = detailAsset;
  activeAssetSnapshotRef.current = activeAssetSnapshot;
  selectedAssetIdsRef.current = selectedAssetIds;
  workspaceModeRef.current = workspaceMode;
  workflowToolRef.current = workflowTool;

  const cancelFullSelectionRequest = useCallback(() => {
    fullSelectionRequestGenerationRef.current += 1;
    fullSelectionInFlightRef.current = false;
    rangeSelectionGenerationRef.current += 1;
    setSelectingAllMatches(false);
  }, []);

  const clearSelection = useCallback(() => {
    markNavigationRevisionRef.current += 1;
    cancelFullSelectionRequest();
    setSelectedAssetIds([]);
    setSelectionAnchorId(null);
  }, [cancelFullSelectionRequest, setSelectionAnchorId]);

  const setCurrentLibraryId = useCallback((next: ValueUpdater<number | null>) => {
    setAssetQuery((current) => {
      const libraryId = typeof next === "function" ? next(current.libraryId) : next;
      if (
        libraryId === current.libraryId &&
        (libraryId === null ||
          (!current.filter.favoriteOnly && current.filter.collectionId === null))
      ) {
        return current;
      }
      return updateAssetQueryLibrary(current, libraryId);
    });
  }, []);

  function setFilterState(next: AssetFilter) {
    setAssetQuery((current) => updateAssetQueryFilter(current, next));
  }

  function invalidateAssetRequests() {
    // Ignore any in-flight page or query result as soon as the user edits search.
    // Tauri invoke requests cannot be cancelled from the frontend, but stale
    // completions must not overwrite the next result set.
    assetLoadGenerationRef.current += 1;
    nextAssetPageRef.current = 1;
    hasMoreAssetsRef.current = false;
    loadingMoreAssetsRef.current = false;
    setHasMoreAssets(false);
    setLoadingMoreAssets(false);
  }

  function setPage(next: ValueUpdater<number>) {
    setAssetQuery((current) => {
      const page = typeof next === "function" ? next(current.page) : next;
      return updateAssetQueryPage(current, page);
    });
  }

  function setSort(next: SortField) {
    setAssetQuery((current) =>
      normalizeAssetQueryV1({
        ...current,
        sort: next,
        sortColor: isColorSortField(next) ? (current.sortColor ?? "red") : current.sortColor,
        page: 1,
      }),
    );
  }

  function setSortColor(next: SortColor) {
    setAssetQuery((current) => normalizeAssetQueryV1({ ...current, sortColor: next, page: 1 }));
  }

  function setDirection(next: ValueUpdater<SortDirection>) {
    setAssetQuery((current) => {
      const direction = typeof next === "function" ? next(current.direction) : next;
      return normalizeAssetQueryV1({ ...current, direction });
    });
  }

  const loadMoreAssets = useCallback(async (): Promise<AssetListItem[]> => {
    if (
      !catalogReady ||
      !browseRootActive ||
      !hasMoreAssetsRef.current ||
      loadingMoreAssetsRef.current
    ) {
      return [];
    }

    const generation = assetLoadGenerationRef.current;
    const page = nextAssetPageRef.current;
    loadingMoreAssetsRef.current = true;
    setLoadingMoreAssets(true);
    try {
      const result = await requestAssetPage(
        {
          ...assetQueryRef.current,
          page,
          pageSize: PAGE_SIZE,
        },
        1,
        refreshKeyRef.current,
      );
      if (generation !== assetLoadGenerationRef.current) return [];

      setAssets((current) => {
        const existingIds = new Set(current.map((asset) => asset.id));
        return [...current, ...result.items.filter((asset) => !existingIds.has(asset.id))];
      });
      setAssetTotal(result.total);
      nextAssetPageRef.current = result.page + 1;
      const nextHasMore = result.items.length > 0 && result.page * result.pageSize < result.total;
      hasMoreAssetsRef.current = nextHasMore;
      setHasMoreAssets(nextHasMore);
      return result.items;
    } catch (reason: unknown) {
      if (generation === assetLoadGenerationRef.current) setError(messageFrom(reason));
      return [];
    } finally {
      if (generation === assetLoadGenerationRef.current) {
        loadingMoreAssetsRef.current = false;
        setLoadingMoreAssets(false);
      }
    }
  }, [browseRootActive, catalogReady]);

  const captureGridViewportPosition = useCallback(() => {
    if (viewMode !== "grid" || workspaceMode !== "library") return;
    const element = gridResultsRef.current;
    if (element) {
      gridViewportSnapshotRef.current = { key: gridViewportKey, scrollTop: element.scrollTop };
    }
  }, [gridViewportKey, viewMode, workspaceMode]);

  const persistSessionSnapshot = useCallback(() => {
    const snapshot = sessionSnapshotRef.current;
    const token = sessionWriterTokenRef.current;
    if (!sessionWriteAllowedRef.current || !snapshot || !token) return;
    const revision = ++sessionRevisionRef.current;
    void savePersistentPhotoSession(snapshot, token, revision).then((saved) => {
      if (revision !== sessionRevisionRef.current) return;
      if (!saved) throw new Error("会话写入已被其他会话取代。");
      sessionStorageWarningRef.current = false;
    }).catch((reason: unknown) => {
      if (revision !== sessionRevisionRef.current || sessionStorageWarningRef.current) return;
      sessionStorageWarningRef.current = true;
      setError(`无法保存当前会话：${messageFrom(reason)}`);
    });
  }, []);

  const sessionRoot: SessionRoot | null = filter.collectionId !== null
    ? { kind: "collection", collectionId: filter.collectionId }
    : filter.favoriteOnly ? { kind: "favorites" }
    : allSourceActive ? { kind: "all" }
    : currentLibraryId !== null
      ? (() => {
          const source = libraries.find((item) => item.id === currentLibraryId);
          return source ? { kind: "source" as const, identityKey: source.sourceIdentityKey } : null;
        })()
      : null;
  if (sessionScrollScopeRef.current !== selectionQueryKey) {
    sessionScrollScopeRef.current = selectionQueryKey;
    if (pendingSessionScrollRef.current === null) sessionScrollTopRef.current = 0;
  }
  sessionSnapshotRef.current = sessionReady && catalogId && sessionRoot
    ? {
        version: 1, catalogId, root: sessionRoot, query: assetQuery, viewMode, activeAssetId,
        selectedAssetIds, gridScrollTop: sessionScrollTopRef.current,
      }
    : null;
  useLayoutEffect(() => {
    persistSessionSnapshot();
  }, [sessionReady, catalogId, libraries, selectionQueryKey, assetQuery, viewMode, activeAssetId, selectedAssetIds, persistSessionSnapshot]);
  useEffect(() => () => {
    if (sessionScrollTimerRef.current !== null) window.clearTimeout(sessionScrollTimerRef.current);
  }, []);

  const handleGridResultsScroll = useCallback(
    (event: React.UIEvent<HTMLDivElement>) => {
      if (viewMode !== "grid" || workspaceMode !== "library") return;
      const element = event.currentTarget;
      gridViewportSnapshotRef.current = { key: gridViewportKey, scrollTop: element.scrollTop };
      sessionScrollTopRef.current = element.scrollTop;
      if (sessionSnapshotRef.current) sessionSnapshotRef.current.gridScrollTop = element.scrollTop;
      if (sessionScrollTimerRef.current !== null) window.clearTimeout(sessionScrollTimerRef.current);
      sessionScrollTimerRef.current = window.setTimeout(persistSessionSnapshot, 250);
    },
    [gridViewportKey, viewMode, workspaceMode, persistSessionSnapshot],
  );

  useLayoutEffect(() => {
    if (viewMode !== "grid" || workspaceMode !== "library") return;
    const element = gridResultsRef.current;
    if (!element) return;

    const snapshot = gridViewportSnapshotRef.current;
    if (snapshot?.key === gridViewportKey) {
      element.scrollTop = snapshot.scrollTop;
    } else {
      gridViewportSnapshotRef.current = { key: gridViewportKey, scrollTop: element.scrollTop };
    }
  }, [gridViewportKey, viewMode, workspaceMode]);

  useLayoutEffect(() => {
    if (pendingSessionScrollRef.current === null || !currentAssetPageReady ||
      viewMode !== "grid" || workspaceMode !== "library" || !gridResultsRef.current) return;
    const scrollTop = pendingSessionScrollRef.current;
    gridResultsRef.current.scrollTop = scrollTop;
    gridViewportSnapshotRef.current = { key: gridViewportKey, scrollTop };
    pendingSessionScrollRef.current = null;
  }, [currentAssetPageReady, assetTotal, gridViewportKey, viewMode, workspaceMode]);

  const handleGridZoomWheel = useCallback((event: React.WheelEvent<HTMLDivElement>) => {
    if (!event.ctrlKey || event.deltaY === 0) return;
    event.preventDefault();
    setGridColumns((current) =>
      Math.max(
        GRID_COLUMNS_MIN,
        Math.min(
          GRID_COLUMNS_MAX,
          current + (event.deltaY < 0 ? -GRID_COLUMNS_STEP : GRID_COLUMNS_STEP),
        ),
      ),
    );
  }, []);

  useEffect(() => {
    let active = true;
    let unlistenSemantic: (() => void) | null = null;
    let unlistenSubject: (() => void) | null = null;
    const semanticSubscription = subscribeSemanticStatus((status) => {
      if (!active) return;
      semanticStatusRevisionRef.current += 1;
      semanticStatusRef.current = status;
      setSemanticStatus(status);
      setSemanticStatusReadError(null);
      setSemanticPreparationError(null);
    }).then((nextUnlisten) => {
      if (active) unlistenSemantic = nextUnlisten;
      else nextUnlisten();
    });
    const subjectSubscription = subscribeSubjectStatus((status) => {
      if (!active) return;
      subjectStatusRevisionRef.current += 1;
      subjectStatusRef.current = status;
      setSubjectStatus(status);
      setSubjectStatusReadError(null);
      setSubjectPreparationError(null);
    }).then((nextUnlisten) => {
      if (active) unlistenSubject = nextUnlisten;
      else nextUnlisten();
    });
    void Promise.allSettled([semanticSubscription, subjectSubscription]);
    return () => {
      active = false;
      unlistenSemantic?.();
      unlistenSubject?.();
    };
  }, []);

  useEffect(() => {
    if (!catalogReady) return undefined;
    let active = true;
    const semanticRevision = semanticStatusRevisionRef.current;
    const subjectRevision = subjectStatusRevisionRef.current;
    void Promise.allSettled([fetchSemanticStatus(), fetchSubjectStatus()]).then(
      ([semanticResult, subjectResult]) => {
        if (!active) return;
        if (semanticResult.status === "fulfilled") {
          if (semanticRevision === semanticStatusRevisionRef.current) {
            semanticStatusRevisionRef.current += 1;
            semanticStatusRef.current = semanticResult.value;
            setSemanticStatus(semanticResult.value);
            setSemanticStatusReadError(null);
          }
        } else if (semanticRevision === semanticStatusRevisionRef.current) {
          setSemanticStatusReadError(messageFrom(semanticResult.reason));
        }
        if (subjectResult.status === "fulfilled") {
          if (subjectRevision === subjectStatusRevisionRef.current) {
            subjectStatusRevisionRef.current += 1;
            subjectStatusRef.current = subjectResult.value;
            setSubjectStatus(subjectResult.value);
            setSubjectStatusReadError(null);
          }
        } else if (subjectRevision === subjectStatusRevisionRef.current) {
          setSubjectStatusReadError(messageFrom(subjectResult.reason));
        }
      },
    );
    return () => {
      active = false;
    };
  }, [catalogReady]);

  useEffect(() => {
    let active = true;
    void fetchGpuCapabilities()
      .then((capabilities) => {
        if (active) {
          gpuCapabilitiesRef.current = capabilities;
          setGpuCapabilities(capabilities);
        }
      })
      .catch(() => {
        // Hardware probing is diagnostic and must not block the main workspace.
      });
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    let cancelled = false;
    if (!catalogReady || currentLibraryId === null) {
      return;
    }
    void fetchFavoriteAssetIds(currentLibraryId)
      .then((ids) => {
        if (!cancelled) setFavoriteAssetIds(new Set(ids));
      })
      .catch((reason) => {
        if (!cancelled) setError(messageFrom(reason));
      });
    return () => {
      cancelled = true;
    };
  }, [catalogReady, currentLibraryId, refreshKey]);

  // The library tree and the collection list are catalog-wide, so they must never
  // wait on a per-library query. Responses are committed by generation instead of
  // being cancelled on re-render, so a slow request can no longer starve the
  // sidebar and leave user-created libraries invisible.
  const catalogTreeGenerationRef = useRef(0);
  const catalogTreeCommittedRef = useRef(0);

  useEffect(() => {
    if (!catalogReady) return;
    const generation = ++catalogTreeGenerationRef.current;
    const commit = (apply: () => void) => {
      if (generation < catalogTreeCommittedRef.current) return;
      catalogTreeCommittedRef.current = generation;
      apply();
    };
    // Loaded independently on purpose: if the tree request fails, the collection
    // list must still arrive, because the sidebar falls back to it.
    void fetchBrowseNodes()
      .then((nextBrowseNodes) => commit(() => setBrowseNodes(nextBrowseNodes)))
      .catch((reason: unknown) => commit(() => setError(messageFrom(reason))));
    void fetchCollections()
      .then((nextCollections) => commit(() => setCollections(nextCollections)))
      .catch((reason: unknown) => commit(() => setError(messageFrom(reason))));
  }, [catalogReady, refreshKey]);

  useEffect(() => {
    try {
      window.localStorage.setItem("photo-organizer-theme", themeMode);
    } catch {
      // Private browsing or a restricted webview may disable local storage.
    }
  }, [themeMode]);

  useEffect(() => {
    const failure = "设置保存失败，当前更改仅在本次运行中生效。";
    if (!persistAppSettings(appSettings)) setError(failure);
    else setError((current) => (current === failure ? null : current));
  }, [appSettings]);

  const requestDataRefresh = useCallback((immediate = false) => {
    if (immediate) {
      setAssetOverrides(new Map());
      if (refreshTimerRef.current !== null) {
        window.clearTimeout(refreshTimerRef.current);
        refreshTimerRef.current = null;
      }
      setRefreshKey((value) => value + 1);
      return;
    }
    if (refreshTimerRef.current !== null) return;
    refreshTimerRef.current = window.setTimeout(() => {
      refreshTimerRef.current = null;
      setAssetOverrides(new Map());
      setRefreshKey((value) => value + 1);
    }, IMPORT_REFRESH_INTERVAL_MS);
  }, []);

  const moveAssetsToLibrary = useCallback(
    async (assetIds: number[], targetLibraryId: number) => {
      const results = await Promise.allSettled(
        assetIds.map((assetId) => assignAssetToLibrary(assetId, targetLibraryId)),
      );
      if (
        results.some((result) => result.status === "fulfilled" && result.value) ||
        results.some((result) => result.status === "rejected")
      ) {
        requestDataRefresh(true);
      }
      const failure = results.find((result) => result.status === "rejected");
      if (failure?.status === "rejected") {
        setError(messageFrom(failure.reason));
      }
    },
    [requestDataRefresh],
  );

  useEffect(() => {
    librariesRef.current = libraries;
    assetAssignmentRef.current = (assetId, targetLibraryId) => {
      void moveAssetsToLibrary(assetId, targetLibraryId);
    };
  }, [libraries, moveAssetsToLibrary]);

  useEffect(() => {
    const findLibraryTarget = (event: PointerEvent): number | null => {
      const pointElement =
        typeof document.elementFromPoint === "function"
          ? document.elementFromPoint(event.clientX, event.clientY)
          : null;
      const element = pointElement ?? event.target;
      if (!(element instanceof Element)) return null;
      const row = element.closest<HTMLElement>("[data-library-drop-id]");
      if (!row) return null;
      const libraryId = Number(row.dataset.libraryDropId);
      return Number.isInteger(libraryId) && libraryId > 0 ? libraryId : null;
    };

    const handlePointerMove = (event: PointerEvent) => {
      const drag = assetPointerDragRef.current;
      const pointerId = event.pointerId || 1;
      if (!drag || drag.pointerId !== pointerId) return;
      const distance = Math.hypot(event.clientX - drag.startX, event.clientY - drag.startY);
      if (!drag.active && distance < 6) return;
      if (!drag.active) {
        drag.active = true;
      }
      event.preventDefault();
      const target = findLibraryTarget(event);
      setAssetDropTargetLibraryId(
        target !== null && librariesRef.current.some((library) => library.id === target)
          ? target
          : null,
      );
    };

    const finishPointerDrag = (event: PointerEvent, cancelled: boolean) => {
      const drag = assetPointerDragRef.current;
      const pointerId = event.pointerId || 1;
      if (!drag || drag.pointerId !== pointerId) return;
      const target = drag.active && !cancelled ? findLibraryTarget(event) : null;
      if (target !== null && librariesRef.current.some((library) => library.id === target)) {
        assetAssignmentRef.current(drag.assetIds, target);
      }
      assetPointerDragRef.current = null;
      setAssetDropTargetLibraryId(null);
    };

    const handlePointerUp = (event: PointerEvent) => finishPointerDrag(event, false);
    const handlePointerCancel = (event: PointerEvent) => finishPointerDrag(event, true);
    document.addEventListener("pointermove", handlePointerMove, { passive: false });
    document.addEventListener("pointerup", handlePointerUp);
    document.addEventListener("pointercancel", handlePointerCancel);
    return () => {
      document.removeEventListener("pointermove", handlePointerMove);
      document.removeEventListener("pointerup", handlePointerUp);
      document.removeEventListener("pointercancel", handlePointerCancel);
    };
  }, []);

  const beginAssetPointerDrag = (
    asset: AssetListItem,
    event: React.PointerEvent<HTMLButtonElement>,
  ) => {
    if (event.button !== undefined && event.button !== 0 && event.button !== -1) return;
    if (selectedAssetIds.includes(asset.id) && !selectionVisibility.ready) return;
    assetPointerDragRef.current = {
      assetIds: selectedAssetIds.includes(asset.id) ? [...scopedSelectedIds] : [asset.id],
      pointerId: event.pointerId || 1,
      startX: event.clientX,
      startY: event.clientY,
      active: false,
    };
  };

  const selectedLibrary = useMemo(
    () => libraries.find((library) => library.id === currentLibraryId) ?? null,
    [libraries, currentLibraryId],
  );
  const activeAsset = useMemo(() => {
    const asset = assets.find((item) => item.id === activeAssetId) ??
      (activeAssetSnapshot?.id === activeAssetId ? activeAssetSnapshot : null);
    const override = asset ? assetOverrides.get(asset.id) : undefined;
    return asset && override ? { ...asset, ...override } : asset;
  }, [activeAssetId, activeAssetSnapshot, assets, assetOverrides]);
  const activeAssetRef = useRef<AssetListItem | null>(activeAsset);
  activeAssetRef.current = activeAsset;
  const previewNeighbors = useMemo(() => {
    if (viewMode !== "single" || activeAssetId === null) return [];
    const stripIndex = previewStripEntries.findIndex((entry) => entry.asset.id === activeAssetId);
    if (stripIndex >= 0) {
      return [
        previewStripEntries[stripIndex - 1]?.asset,
        previewStripEntries[stripIndex + 1]?.asset,
      ].filter((asset): asset is AssetListItem => asset !== undefined);
    }
    const index = assets.findIndex((asset) => asset.id === activeAssetId);
    if (index < 0) return [];
    return [assets[index - 1], assets[index + 1]].filter(
      (asset): asset is AssetListItem => asset !== undefined,
    );
  }, [activeAssetId, assets, previewStripEntries, viewMode]);
  const previewPrefetchAssets = useMemo(
    () => (activeAsset ? [activeAsset, ...previewNeighbors] : []),
    [activeAsset, previewNeighbors],
  );
  const previewController = usePreviewController(
    viewMode === "single" ? activeAsset : null,
    viewMode === "single",
    previewPrefetchAssets,
  );
  const detailBaseAsset = activeAsset ?? (viewMode === "grid" ? (assets[0] ?? null) : null);
  const detailPanelAsset =
    detailAsset !== null &&
    (detailBaseAsset === null ||
      detailAsset.id === detailBaseAsset.id ||
      detailAsset.id === activeAssetId)
      ? {
          ...detailAsset,
          ...(detailBaseAsset && detailAsset.id === detailBaseAsset.id
            ? { rating: detailBaseAsset.rating, colorLabel: detailBaseAsset.colorLabel }
            : {}),
        }
      : detailBaseAsset;
  const scanRunning =
    scanProgress !== null && ["running", "cancelling"].includes(scanProgress.status);
  const semanticRunning =
    semanticProgress !== null &&
    ["queued", "running", "paused", "cancelling", "interrupted"].includes(semanticProgress.status);
  const semanticModelNotice = modelRuntimeNotice(
    "题材模型",
    semanticStatus,
    semanticStatusReadError,
    semanticPreparationError,
  );
  const subjectModelNotice = modelRuntimeNotice(
    "主体模型",
    subjectStatus,
    subjectStatusReadError,
    subjectPreparationError,
  );
  const modelCanRetry =
    modelRuntimeCanRetry(semanticStatus, semanticStatusReadError, semanticPreparationError) ||
    modelRuntimeCanRetry(subjectStatus, subjectStatusReadError, subjectPreparationError);
  const modelPreparationLoading = semanticStatus?.status === "loading";
  const activeFilterCount = countActiveFilters(filter);
  const activeCollection = filter.favoriteOnly
    ? (collections.find((collection) => collection.systemKey === "default_favorites") ?? null)
    : filter.collectionId !== null
      ? (collections.find((collection) => collection.id === filter.collectionId) ?? null)
      : null;
  const activeCollectionHasChildren =
    activeCollection !== null &&
    collections.some((collection) => collection.parentCollectionId === activeCollection.id);
  const collectionSubfilterCount = countActiveFilters({
    ...filter,
    favoriteOnly: false,
    collectionId: null,
  });
  const canRemoveFromCurrentCollection =
    activeCollection !== null && !activeCollectionHasChildren && collectionSubfilterCount === 0;
  const canMoveFromCurrentCollection =
    canRemoveFromCurrentCollection && activeCollection?.collectionKind === "manual";
  const browseRootLabel =
    activeCollection?.name ??
    (filter.favoriteOnly
      ? "默认收藏"
      : filter.collectionId !== null
        ? "收藏夹"
        : allSourceActive
          ? "全部照片"
          : (selectedLibrary?.name ?? "未选择图库"));
  const effectiveGridColumns = gridColumns;
  const currentScope = useMemo<AssetScopeInputV1>(() => {
    const ids = stableAssetIds(scopedSelectedIds);
    return selectedAssetIds.length > 0
      ? { kind: "selection", query: assetQuery, assetIds: ids }
      : { kind: "query", query: assetQuery };
  }, [assetQuery, selectedAssetIds.length, scopedSelectedIds]);
  const currentScopeDescription = useMemo(
    () => describeAssetScopeV1(currentScope, assetTotal),
    [assetTotal, currentScope],
  );
  const activeFilterConditions = useMemo(
    () => buildFilterConditions(filter, semanticCatalog, collections),
    [filter, semanticCatalog, collections],
  );
  const libraryName = browseRootLabel === "未选择图库" ? "PhotoOrganizer" : browseRootLabel;
  const taskLibraryName = (libraryId: number | null) =>
    libraryId === null
      ? null
      : (libraries.find((library) => library.id === libraryId)?.name ?? null);
  const scanTaskName =
    scanProgress === null
      ? null
      : (taskLibraryName(scanProgress.libraryId) ?? selectedLibrary?.name ?? "当前图库");
  const semanticTaskName =
    semanticProgress === null
      ? null
      : (activeCollection?.name ??
        taskLibraryName(semanticProgress.libraryId) ??
        selectedLibrary?.name ??
        "当前图库");

  useEffect(() => {
    if (!filterPopoverOpen) return undefined;

    const handlePointerDown = (event: PointerEvent) => {
      const target = event.target;
      if (target instanceof Node && !filterPopoverRef.current?.contains(target)) {
        setFilterPopoverOpen(false);
      }
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || event.isComposing) return;
      event.preventDefault();
      event.stopPropagation();
      setFilterPopoverOpen(false);
    };

    document.addEventListener("pointerdown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("pointerdown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [filterPopoverOpen]);

  useEffect(() => {
    if (!isDesktopRuntime()) return undefined;
    let active = true;
    void waitForCatalogReady()
      .then(() => {
        if (active) setCatalogReady(true);
      })
      .catch((reason: unknown) => {
        if (!active) return;
        const message = messageFrom(reason);
        setCatalogStartupError(message);
        setLoading(false);
      });
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    if (!catalogReady) return undefined;
    let active = true;
    void fetchLibraries()
      .then(async (nextLibraries) => {
        if (!active) return;
        setLibraries(nextLibraries);
        setCatalogStartupError(null);
        // Start browsing immediately while the session is opened in the background.
        if (!allSourceActiveRef.current) {
          setCurrentLibraryId((current) =>
            current !== null && nextLibraries.some((library) => library.id === current)
              ? current
              : (nextLibraries[0]?.id ?? null),
          );
        }
        setLoading(false);
        let identity: string | null = null;
        try {
          identity = await getCatalogId();
        } catch (reason) {
          if (active) setError(`无法读取图库身份，会话未保存：${messageFrom(reason)}`);
        }
        if (!active) return;
        if (identity) setCatalogId(identity);
        let initialSession: PhotoSession | null = null;
        let sessionWarning: string | null = null;
        if (identity) {
          try {
            const opened = await openPersistentPhotoSession(identity);
            if (!active) return;
            sessionWriterTokenRef.current = opened.writerToken;
            initialSession = opened.session;
            sessionWarning = opened.warning;
            if (sessionWarning) setError(sessionWarning);
          } catch (reason) {
            if (!active) return;
            setError(`无法读取上次会话，会话未保存：${messageFrom(reason)}`);
          }
        }
        if (!active) return;
        let restored = false;
        if (initialSession && identity === initialSession.catalogId && !sessionInteractedRef.current) {
          try {
            let root: SessionRoot | null = initialSession.root;
            let libraryId: number | null = null;
            if (root.kind === "source") {
              const identityKey = root.identityKey;
              const source = nextLibraries.find((item) => item.sourceIdentityKey === identityKey);
              if (source) libraryId = source.id;
              else root = null;
            } else if (root.kind === "collection") {
              const collections = await fetchCollections();
              const collectionId = root.collectionId;
              if (!collections.some((item) => item.id === collectionId)) root = null;
            }
            if (root) {
              const browseRoot = root.kind === "source"
                ? { kind: "source" as const, libraryId: libraryId! }
                : root;
              const query = updateAssetQueryBrowseRoot(
                { ...initialSession.query, libraryId, page: 1, pageSize: PAGE_SIZE },
                browseRoot,
              );
              const rootQuery = updateAssetQueryBrowseRoot(createAssetQueryV1(null, PAGE_SIZE), browseRoot);
              const [rootIds, position] = await Promise.all([
                initialSession.selectedAssetIds.length
                  ? fetchMatchingAssetIds(rootQuery)
                  : Promise.resolve([] as number[]),
                initialSession.activeAssetId === null
                  ? Promise.resolve(null)
                  : fetchAssetPosition(assetQueryFromV1(query), initialSession.activeAssetId),
              ]);
              if (!active) return;
              if (!sessionInteractedRef.current) {
                const allowed = new Set(rootIds);
                const selected = initialSession.selectedAssetIds.filter((id) => allowed.has(id));
                const missing = initialSession.selectedAssetIds.length - selected.length;
                setAllSourceActive(root.kind === "all");
                allSourceActiveRef.current = root.kind === "all";
                setAssetQuery(query);
                setSelectedAssetIds(selected);
                setViewMode(initialSession.viewMode);
                setActiveAssetId(position === null ? null : initialSession.activeAssetId);
                setActiveAssetSnapshot(null);
                setDetailAsset(null);
                activeAssetIndexRef.current = position;
                pendingSessionPositionRef.current = initialSession.activeAssetId !== null && position !== null
                  ? { id: initialSession.activeAssetId, position }
                  : null;
                pendingSessionScrollRef.current = initialSession.gridScrollTop;
                sessionScrollTopRef.current = initialSession.gridScrollTop;
                if (missing || (initialSession.activeAssetId !== null && position === null)) {
                  setError(`上次会话中有 ${missing} 张已选照片无法在当前图库找到${initialSession.activeAssetId !== null && position === null ? "，上次浏览的照片也不再匹配" : ""}。`);
                }
                restored = true;
              }
            }
          } catch (reason) {
            if (active) setError(`无法恢复上次会话：${messageFrom(reason)}`);
          }
        }
        if (!active) return;
        const currentQuery = assetQueryRef.current;
        const changedWhileOpening = sessionInteractedRef.current && (
          selectedAssetIdsRef.current.length > 0 ||
          (viewModeRef.current === "grid" && activeAssetIdRef.current !== null) ||
          viewModeRef.current !== appSettingsRef.current.startupView ||
          currentQuery.libraryId !== (nextLibraries[0]?.id ?? null) ||
          JSON.stringify(currentQuery.filter) !== JSON.stringify(emptyAssetFilter) ||
          currentQuery.sort !== "capture_time" || currentQuery.direction !== "desc" ||
          allSourceActiveRef.current
        );
        // Opening a dialog or pressing an unrelated key must never replace an
        // unrecovered session with the default empty selection.
        sessionWriteAllowedRef.current = !!sessionWriterTokenRef.current &&
          ((!initialSession && !sessionWarning) || restored || changedWhileOpening);
        if (initialSession && !restored && !sessionInteractedRef.current) {
          setError((current) => current ?? "上次会话所属的图库目录已不可用，未恢复选择。");
        }
        setSessionReady(true);
      })
      .catch((reason: unknown) => {
        if (!active) return;
        const message = messageFrom(reason);
        setCatalogStartupError(message);
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    void fetchSemanticCatalog()
      .then((catalog) => {
        if (active) setSemanticCatalog(catalog);
      })
      .catch(() => {});
    void fetchClassificationRegistry()
      .then((registry) => {
        if (active) setClassificationRegistry(registry);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [catalogReady, setCurrentLibraryId]);

  useEffect(() => {
    if (!searchPending) return undefined;

    const timeout = window.setTimeout(() => setSearchPending(false), TEXT_SEARCH_DEBOUNCE_MS);
    return () => window.clearTimeout(timeout);
  }, [filter.search, searchPending]);

  useEffect(() => {
    const previous = previousSelectionQueryStateRef.current;
    if (previous.selectionQueryKey === selectionQueryKey) return;
    previousSelectionQueryStateRef.current = { selectionQueryKey, selectionMembershipKey };
    setAssetContextMenu(null);
    if (batchEditorAssetIdsRef.current !== null) {
      setBatchEditorAssetIds(null);
      setBatchEditorOpen(false);
    }
    setWorkflowAssetScope(null);
    fullSelectionRequestGenerationRef.current += 1;
    fullSelectionInFlightRef.current = false;
    setSelectingAllMatches(false);
    setSelectionAnchorId(null);
  }, [selectionMembershipKey, selectionQueryKey, setSelectionAnchorId]);

  useLayoutEffect(() => {
    if (!assetContextMenu) return undefined;
    const menu = assetContextMenuRef.current;
    if (!menu) return undefined;
    const positionMenu = () => {
      const currentMenu = assetContextMenuRef.current;
      if (!currentMenu) return;
      const rect = currentMenu.getBoundingClientRect();
      const point = clampContextMenuPoint(
        assetContextMenu.point,
        { width: rect.width, height: rect.height },
        { width: window.innerWidth, height: window.innerHeight },
      );
      if (point.x !== assetContextMenu.point.x || point.y !== assetContextMenu.point.y) {
        setAssetContextMenu((current) => (current ? { ...current, point } : current));
      }
    };
    positionMenu();
    menu.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus({
      preventScroll: true,
    });
    window.addEventListener("resize", positionMenu);
    return () => window.removeEventListener("resize", positionMenu);
  }, [assetContextMenu]);

  useEffect(() => {
    if (!assetContextMenu) return undefined;
    const dismissOutside = (event: PointerEvent) => {
      if (event.target instanceof Node && !assetContextMenuRef.current?.contains(event.target)) {
        setAssetContextMenu(null);
      }
    };
    document.addEventListener("pointerdown", dismissOutside);
    return () => document.removeEventListener("pointerdown", dismissOutside);
  }, [assetContextMenu]);

  useEffect(() => {
    let active = true;
    if (!catalogReady) return undefined;
    if (!browseRootActive) {
      assetLoadGenerationRef.current += 1;
      hasMoreAssetsRef.current = false;
      loadingMoreAssetsRef.current = false;
      return undefined;
    }
    const generation = ++assetLoadGenerationRef.current;
    nextAssetPageRef.current = 1;
    hasMoreAssetsRef.current = false;
    loadingMoreAssetsRef.current = false;
    if (searchPending)
      return () => {
        active = false;
      };
    queueMicrotask(() => {
      if (!active || generation !== assetLoadGenerationRef.current) return;
      setHasMoreAssets(false);
      setLoadingMoreAssets(false);
    });
    previewWindowGenerationRef.current += 1;
    previewNavigationGenerationRef.current += 1;
    previewStripPagesRef.current.clear();
    currentPreviewPositionRef.current = null;
    activeAssetIndexRef.current = null;
    previewStripEntriesRef.current = [];
    const request = requestAssetPage(
      { ...assetQuery, page: 1, pageSize: PAGE_SIZE },
      0,
      refreshKeyRef.current,
    );
    void request
      .then((result) => {
        if (!active || generation !== assetLoadGenerationRef.current) return;
        const fullQuery = assetQueryFromV1({ ...assetQuery, page: 1, pageSize: PAGE_SIZE });
        setAssets(result.items);
        setAssetTotal(result.total);
        setAssetsPageQueryKey(fullAssetQueryKey);
        nextAssetPageRef.current = result.page + 1;
        const nextHasMore = result.items.length > 0 && result.page * result.pageSize < result.total;
        hasMoreAssetsRef.current = nextHasMore;
        setHasMoreAssets(nextHasMore);

        const pendingLocatePosition = pendingLocatePositionRef.current;
        if (pendingLocatePosition !== undefined) {
          pendingLocatePositionRef.current = undefined;
          if (pendingLocatePosition !== null) {
            setVirtualGridScrollTargetIndex(pendingLocatePosition);
          }
        }

        const candidateId = activeAssetIdRef.current;
        const immediateMatch =
          candidateId === null
            ? null
            : (result.items.find((item) => item.id === candidateId) ?? null);
        if (immediateMatch) {
          activeAssetIndexRef.current =
            candidateId === null ? 0 : result.items.findIndex((item) => item.id === candidateId);
          setActiveAssetId(immediateMatch.id);
          setActiveAssetSnapshot(immediateMatch);
          setDetailAsset(immediateMatch);
          return;
        }
        if (candidateId === null) {
          const firstAsset = viewModeRef.current === "single" ? (result.items[0] ?? null) : null;
          activeAssetIndexRef.current = firstAsset ? 0 : null;
          setActiveAssetId(firstAsset?.id ?? null);
          setActiveAssetSnapshot(firstAsset);
          setDetailAsset(firstAsset);
          return;
        }
        if (candidateId !== null) {
          void fetchAssetMembership(fullQuery, candidateId)
            .then((match) => {
              if (
                !active ||
                generation !== assetLoadGenerationRef.current ||
                activeAssetIdRef.current !== candidateId
              ) {
                return;
              }
              const resolved = match ?? result.items[0] ?? null;
              activeAssetIndexRef.current =
                resolved && pendingSessionPositionRef.current?.id === resolved.id
                  ? pendingSessionPositionRef.current.position
                  : resolved && result.items[0]?.id === resolved.id ? 0 : null;
              pendingSessionPositionRef.current = null;
              setActiveAssetId(resolved?.id ?? null);
              setActiveAssetSnapshot(resolved);
              setDetailAsset(resolved);
            })
            .catch((reason: unknown) => {
              if (active && generation === assetLoadGenerationRef.current) {
                setError(messageFrom(reason));
              }
            });
        } else {
          activeAssetIndexRef.current = null;
          setActiveAssetId(null);
          setActiveAssetSnapshot(null);
          setDetailAsset(null);
        }
      })
      .catch((reason: unknown) => {
        if (active && generation === assetLoadGenerationRef.current) {
          setError(messageFrom(reason));
          setAssets([]);
          setAssetTotal(0);
          setAssetsPageQueryKey(fullAssetQueryKey);
        }
      })
      .finally(() => {
        if (active && generation === assetLoadGenerationRef.current) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [
    assetQuery,
    fullAssetQueryKey,
    refreshKey,
    browseRootActive,
    searchPending,
    catalogReady,
    replacePreviewStripEntries,
  ]);

  useEffect(() => {
    let active = true;
    if (activeAssetId === null) {
      return undefined;
    }
    void fetchAssetDetail(activeAssetId)
      .then((detail) => {
        if (active && detail) {
          setDetailAsset(detail);
          if (activeAssetIdRef.current === detail.id) setActiveAssetSnapshot(detail);
          setAssets((current) =>
            current.map((item) => (item.id === detail.id ? { ...item, ...detail } : item)),
          );
        }
      })
      .catch((reason: unknown) => {
        if (active) setError(messageFrom(reason));
      });
    return () => {
      active = false;
    };
  }, [activeAssetId, refreshKey]);

  useEffect(() => {
    return () => {
      if (refreshTimerRef.current !== null) {
        window.clearTimeout(refreshTimerRef.current);
        refreshTimerRef.current = null;
      }
      if (locateNoticeTimerRef.current !== null) {
        window.clearTimeout(locateNoticeTimerRef.current);
        locateNoticeTimerRef.current = null;
      }
    };
  }, []);

  const semanticGroupsGenerationRef = useRef(0);
  const semanticGroupsCommittedRef = useRef(0);

  useEffect(() => {
    if (!catalogReady || currentLibraryId === null) return;
    const fetchProgressRevision = semanticProgressRevisionRef.current;
    const generation = ++semanticGroupsGenerationRef.current;
    if (refreshKey > 0) {
      void fetchLibraries()
        .then((nextLibraries) => {
          setLibraries(nextLibraries);
        })
        .catch((reason: unknown) => {
          setError(messageFrom(reason));
        });
    }
    // Semantic groups only feed the grouping control, so they load on their own
    // and can never delay the library tree or the asset grid.
    void Promise.all([
      fetchSemanticGroups(currentLibraryId),
      fetchSemanticProgress(currentLibraryId),
    ])
      .then(([nextGroups, progress]) => {
        if (generation >= semanticGroupsCommittedRef.current) {
          semanticGroupsCommittedRef.current = generation;
          setSemanticGroups(nextGroups);
        }
        if (fetchProgressRevision !== semanticProgressRevisionRef.current) return;
        if (progress) {
          acceptSemanticProgress(progress);
        } else if (semanticJobIdRef.current === null) {
          semanticProgressRevisionRef.current += 1;
          semanticProgressRef.current = null;
          setSemanticProgress(null);
        }
      })
      .catch((reason: unknown) => {
        if (fetchProgressRevision === semanticProgressRevisionRef.current) {
          setError(messageFrom(reason));
        }
      });
  }, [acceptSemanticProgress, refreshKey, currentLibraryId, catalogReady]);

  useEffect(() => {
    let disposed = false;
    let stopScan: (() => void) | undefined;
    let stopSemantic: (() => void) | undefined;
    void subscribeScanProgress((progress) => {
      if (disposed) return;
      if (!acceptScanProgress(progress)) return;
      if (progress.libraryId !== null) setCurrentLibraryId(progress.libraryId);
      if (isTerminalScanStatus(progress.status)) {
        if (scanCancelRequestRef.current?.taskId === progress.taskId) {
          scanCancelRequestRef.current = null;
          scanControlTokenRef.current += 1;
        }
        setCancellingScan(false);
        requestDataRefresh(true);
      }
    }).then((stop) => {
      if (disposed) stop();
      else stopScan = stop;
    });
    void subscribeSemanticProgress((progress) => {
      if (disposed) return;
      if (!acceptSemanticProgress(progress)) return;
      if (isTerminalSemanticStatus(progress.status)) {
        if (semanticControlRequestRef.current?.jobId === progress.jobId) {
          semanticControlRequestRef.current = null;
          semanticControlTokenRef.current += 1;
          setSemanticControlBusy(false);
        }
        requestDataRefresh(true);
      }
    }).then((stop) => {
      if (disposed) stop();
      else stopSemantic = stop;
    });
    return () => {
      disposed = true;
      stopScan?.();
      stopSemantic?.();
    };
  }, [acceptScanProgress, acceptSemanticProgress, requestDataRefresh, setCurrentLibraryId]);

  function updateFilter(next: AssetFilter) {
    const normalized = {
      ...next,
      toneLabels: [],
      saturationLevels: [],
      ratings: next.ratings.length > 1 ? [Math.max(...next.ratings)] : next.ratings,
    };
    const searchChanged = normalized.search !== (assetQueryRef.current.filter.search ?? null);
    if (searchChanged) {
      invalidateAssetRequests();
      setSearchPending(true);
    }
    setFilterState(normalized);
    setPage(1);
  }

  async function importFolder() {
    setError(null);
    try {
      const rootPath = await chooseLibraryFolder();
      if (!rootPath) return;
      setIncludeImportSubfolders(false);
      setIncludeImportSubfolderImages(true);
      setPendingImportPath(rootPath);
    } catch (reason) {
      setError(messageFrom(reason));
    }
  }

  async function confirmImport() {
    if (!pendingImportPath) return;
    const rootPath = pendingImportPath;
    try {
      const result = await startLibraryScan(rootPath, {
        includeSubfolders: includeImportSubfolders,
        includeSubfolderImages: includeImportSubfolderImages,
        importWorkerCount: appSettings.importWorkerCount,
      });
      setPendingImportPath(null);
      beginScanProgress({
        taskId: result.taskId,
        libraryId: null,
        status: "running",
        stage: "preparing",
        discovered: 0,
        processed: 0,
        succeeded: 0,
        failed: 0,
        skipped: 0,
        missing: 0,
        currentPath: rootPath,
        error: null,
      });
    } catch (reason) {
      setError(messageFrom(reason));
    }
  }

  async function cancelScan() {
    const progress = scanProgressRef.current;
    if (!progress || isTerminalScanStatus(progress.status)) return;
    if (scanCancelRequestRef.current?.taskId === progress.taskId) return;
    const taskId = progress.taskId;
    const token = scanControlTokenRef.current + 1;
    scanControlTokenRef.current = token;
    scanCancelRequestRef.current = { taskId, token };
    setCancellingScan(true);
    try {
      const result = await cancelLibraryScan(taskId);
      const request = scanCancelRequestRef.current;
      if (!request || request.taskId !== taskId || request.token !== token) return;
      scanCancelRequestRef.current = null;
      if (!result.accepted) {
        setCancellingScan(false);
        setError("扫描任务已经结束，无法再次取消。");
      }
    } catch (reason) {
      if (
        scanCancelRequestRef.current?.taskId !== taskId ||
        scanCancelRequestRef.current.token !== token
      ) {
        return;
      }
      scanCancelRequestRef.current = null;
      setError(messageFrom(reason));
      setCancellingScan(false);
    }
  }

  async function ensureAnalysisModels() {
    const currentRequestedBackend = () =>
      preferredAnalysisBackend(
        gpuCapabilitiesRef.current,
        appSettingsRef.current.gpuAccelerationEnabled,
      );
    while (true) {
      const requestedBackend = currentRequestedBackend();
      let nextSemanticStatus = semanticStatusRef.current;
      if (nextSemanticStatus?.status === "loading") {
        return { nextSemanticStatus, requestedBackend };
      }
      if (
        nextSemanticStatus?.status !== "ready" ||
        topicModelIdFromStatus(nextSemanticStatus) !== TOPIC_MODEL_ID ||
        nextSemanticStatus.selectedBackend !== requestedBackend
      ) {
        const statusRevision = semanticStatusRevisionRef.current;
        const preparedStatus = await prepareSemanticModel(TOPIC_MODEL_ID, requestedBackend);
        if (currentRequestedBackend() !== requestedBackend) continue;
        if (statusRevision === semanticStatusRevisionRef.current) {
          semanticStatusRevisionRef.current += 1;
          semanticStatusRef.current = preparedStatus;
          setSemanticStatus(preparedStatus);
          setSemanticStatusReadError(null);
          setSemanticPreparationError(null);
        }
        nextSemanticStatus = semanticStatusRef.current;
        if (
          requestedBackend === "direct_ml" &&
          nextSemanticStatus?.selectedBackend !== requestedBackend
        ) {
          reportGpuFallback(
            nextSemanticStatus?.message || "DirectML 模型会话未通过，当前分析已回退 CPU。",
          );
        }
        if (currentRequestedBackend() !== requestedBackend) continue;
      }

      nextSemanticStatus = semanticStatusRef.current;
      if (nextSemanticStatus?.status === "loading" || nextSemanticStatus?.status !== "ready") {
        return { nextSemanticStatus, requestedBackend };
      }

      const nextSubjectStatus = subjectStatusRef.current;
      const subjectNeedsPreparation =
        nextSubjectStatus === null ||
        (nextSubjectStatus.status !== "ready" && nextSubjectStatus.status !== "partial") ||
        nextSubjectStatus.selectedBackend !== requestedBackend;
      if (nextSubjectStatus?.status !== "loading" && subjectNeedsPreparation) {
        const statusRevision = subjectStatusRevisionRef.current;
        try {
          const preparedStatus = await prepareSubjectModel(requestedBackend);
          if (currentRequestedBackend() !== requestedBackend) continue;
          if (statusRevision === subjectStatusRevisionRef.current) {
            subjectStatusRevisionRef.current += 1;
            subjectStatusRef.current = preparedStatus;
            setSubjectStatus(preparedStatus);
            setSubjectStatusReadError(null);
            setSubjectPreparationError(null);
          }
        } catch (reason) {
          if (currentRequestedBackend() !== requestedBackend) continue;
          if (statusRevision === subjectStatusRevisionRef.current) {
            setSubjectPreparationError(messageFrom(reason));
          }
        }
      }
      if (currentRequestedBackend() !== requestedBackend) continue;
      return { nextSemanticStatus, requestedBackend };
    }
  }

  function isReanalysisDisabled(library: LibrarySummary) {
    if (analysisActionBusy || modelPreparationLoading) return true;
    const activeLibraryId = semanticProgress?.libraryId;
    if (!semanticRunning || activeLibraryId === null || activeLibraryId === undefined) return false;
    return (
      library.id === activeLibraryId ||
      descendantLibraries(library.id, libraries).some((item) => item.id === activeLibraryId) ||
      descendantLibraries(activeLibraryId, libraries).some((item) => item.id === library.id)
    );
  }

  async function runLibrarySemanticAnalysis(libraryId: number, force: boolean) {
    if (analysisActionBusyRef.current) return;
    analysisActionBusyRef.current = true;
    setAnalysisActionBusy(true);
    setError(null);
    let preparingModels = true;
    try {
      const { nextSemanticStatus } = await ensureAnalysisModels();
      preparingModels = false;
      if (nextSemanticStatus?.status !== "ready") {
        return;
      }
      const { jobId } = await startSemanticAnalysis(libraryId, force, {
        batchSize: effectiveAnalysisBatchSize(
          appSettingsRef.current.analysisBatchSize,
          gpuCapabilitiesRef.current,
          nextSemanticStatus.selectedBackend === "direct_ml",
        ),
      });
      beginSemanticProgress(pendingSemanticProgress(jobId, libraryId, nextSemanticStatus));
    } catch (reason) {
      const message = messageFrom(reason);
      if (preparingModels) setSemanticPreparationError(message);
      setError(message);
    } finally {
      analysisActionBusyRef.current = false;
      setAnalysisActionBusy(false);
    }
  }

  async function prepareOrAnalyze() {
    if (currentLibraryId === null || semanticRunning) return;
    await runLibrarySemanticAnalysis(currentLibraryId, false);
  }

  async function confirmLibraryReanalysis() {
    const library = reanalyzeLibraryRequest;
    if (!library) return;
    if (!librariesRef.current.some((item) => item.id === library.id)) {
      setReanalyzeLibraryRequest(null);
      return;
    }
    if (isReanalysisDisabled(library)) return;
    setReanalyzeLibraryRequest(null);
    await runLibrarySemanticAnalysis(library.id, true);
  }

  async function retryModelPreparation() {
    if (analysisActionBusyRef.current) return;
    analysisActionBusyRef.current = true;
    setAnalysisActionBusy(true);
    setSemanticPreparationError(null);
    setSubjectPreparationError(null);
    try {
      await ensureAnalysisModels();
    } catch (reason) {
      setSemanticPreparationError(messageFrom(reason));
    } finally {
      analysisActionBusyRef.current = false;
      setAnalysisActionBusy(false);
    }
  }

  async function analyzeOne(asset: AssetListItem) {
    if (analysisActionBusyRef.current) return;
    analysisActionBusyRef.current = true;
    setAnalysisActionBusy(true);
    setError(null);
    let preparingModels = true;
    try {
      const { nextSemanticStatus } = await ensureAnalysisModels();
      preparingModels = false;
      if (nextSemanticStatus?.status !== "ready") return;
      const { jobId } = await reanalyzeAsset(asset.libraryId, asset.id, {
        batchSize: effectiveAnalysisBatchSize(
          appSettingsRef.current.analysisBatchSize,
          gpuCapabilitiesRef.current,
          nextSemanticStatus.selectedBackend === "direct_ml",
        ),
      });
      beginSemanticProgress(pendingSemanticProgress(jobId, asset.libraryId, nextSemanticStatus));
    } catch (reason) {
      const message = messageFrom(reason);
      if (preparingModels) setSemanticPreparationError(message);
      setError(message);
    } finally {
      analysisActionBusyRef.current = false;
      setAnalysisActionBusy(false);
    }
  }

  const applyDetailUpdate = useCallback((detail: AssetListItem | null) => {
    if (!detail) return;
    setDetailAsset((current) => current?.id === detail.id ? detail : current);
    setAssetOverrides((current) =>
      new Map(current).set(detail.id, { ...(current.get(detail.id) ?? {}), ...detail }),
    );
    assetsRef.current = assetsRef.current.map((item) =>
      item.id === detail.id ? { ...item, ...detail } : item,
    );
    setAssets((current) =>
      current.map((item) => (item.id === detail.id ? { ...item, ...detail } : item)),
    );
  }, []);

  const applyAssetMarkUpdate = useCallback(
    (assetId: number, update: Partial<Pick<AssetListItem, "rating" | "colorLabel">>) => {
      assetOverridesRef.current = new Map(assetOverridesRef.current).set(assetId, {
        ...(assetOverridesRef.current.get(assetId) ?? {}),
        ...update,
      });
      assetsRef.current = assetsRef.current.map((item) =>
        item.id === assetId ? { ...item, ...update } : item,
      );
      setAssets((current) =>
        current.map((item) => (item.id === assetId ? { ...item, ...update } : item)),
      );
      setDetailAsset((current) => (current?.id === assetId ? { ...current, ...update } : current));
      setAssetOverrides((current) =>
        new Map(current).set(assetId, { ...(current.get(assetId) ?? {}), ...update }),
      );
    },
    [],
  );

  const markTicket = useCallback((assetId: number, enabled: boolean) => {
    if (!enabled || !appSettingsRef.current.autoAdvanceAfterMark ||
      viewModeRef.current !== "single" || workspaceModeRef.current !== "library" ||
      workflowToolRef.current !== null || selectedAssetIdsRef.current.length ||
      activeAssetIdRef.current !== assetId) return null;
    const index = activeAssetIndexRef.current;
    const position = currentPreviewPositionRef.current;
    const cached = (position === null ? null : previewStripEntriesRef.current.find((entry) => entry.position === position + 1)?.asset) ??
      (index === null ? null : assetsRef.current[index + 1]);
    const next = cached
      ? Promise.resolve(cached)
      : index !== null && index >= assetTotalRef.current - 1
        ? Promise.resolve(null)
        : fetchAssetNeighbor(assetQueryFromV1({ ...assetQueryRef.current, page: 1, pageSize: PAGE_SIZE }), assetId, "next").catch(() => null);
    return {
      id: assetId, revision: markNavigationRevisionRef.current, queryKey: selectionQueryKeyRef.current,
      next, nextIndex: index === null ? undefined : index + 1,
    };
  }, []);

  const queueManualMark = useCallback((key: string, version: number, write: () => Promise<unknown>) => {
    const previous = manualMarkQueueRef.current.get(key) ?? Promise.resolve();
    const pending = previous.catch(() => {}).then(() => {
      if (manualMarkRequestVersionRef.current.get(key) !== version) return;
      return write();
    });
    manualMarkQueueRef.current.set(key, pending);
    void pending.finally(() => {
      if (manualMarkQueueRef.current.get(key) === pending) manualMarkQueueRef.current.delete(key);
    }).catch(() => {});
    return pending;
  }, []);

  const editAssetRating = useCallback(
    async (assetId: number, rating: number, allowAdvance = false) => {
      const previous = assetOverridesRef.current.get(assetId)?.rating ??
        assetsRef.current.find((item) => item.id === assetId)?.rating ??
        previewStripEntriesRef.current.find((entry) => entry.asset.id === assetId)?.asset.rating ??
        (detailAssetRef.current?.id === assetId ? detailAssetRef.current.rating : 0);
      const ticket = markTicket(assetId, allowAdvance && rating > 0 && previous !== rating);
      const key = `${assetId}:rating`;
      const requestVersion = (manualMarkRequestVersionRef.current.get(key) ?? 0) + 1;
      manualMarkRequestVersionRef.current.set(key, requestVersion);
      applyAssetMarkUpdate(assetId, { rating });
      try {
        await queueManualMark(key, requestVersion, () => updateAssetRatingApi(assetId, rating));
        const next = ticket ? await ticket.next : null;
        if (manualMarkRequestVersionRef.current.get(key) === requestVersion) {
          if (ticket) markAdvanceRef.current(ticket.id, ticket.revision, ticket.queryKey, next, ticket.nextIndex);
          if (groupBy === "rating" || assetQuery.filter.ratings.length > 0) {
            requestDataRefresh(true);
          }
        }
      } catch (reason) {
        if (manualMarkRequestVersionRef.current.get(key) === requestVersion) {
          applyAssetMarkUpdate(assetId, { rating: previous });
        }
        setError(messageFrom(reason));
      }
    },
    [
      applyAssetMarkUpdate,
      assetQuery.filter.ratings.length,
      groupBy,
      markTicket,
      queueManualMark,
      requestDataRefresh,
    ],
  );

  const editAssetColorLabel = useCallback(
    async (assetId: number, colorLabel: ManualColorLabel | null, allowAdvance = false) => {
      const override = assetOverridesRef.current.get(assetId);
      const previous = override?.colorLabel !== undefined ? override.colorLabel :
        ((assetsRef.current.find((item) => item.id === assetId) ??
          previewStripEntriesRef.current.find((entry) => entry.asset.id === assetId)?.asset ??
          (detailAssetRef.current?.id === assetId ? detailAssetRef.current : null))?.colorLabel ?? null);
      const ticket = markTicket(assetId, allowAdvance && colorLabel !== null && previous !== colorLabel);
      const key = `${assetId}:color`;
      const requestVersion = (manualMarkRequestVersionRef.current.get(key) ?? 0) + 1;
      manualMarkRequestVersionRef.current.set(key, requestVersion);
      applyAssetMarkUpdate(assetId, { colorLabel });
      try {
        await queueManualMark(key, requestVersion, () => updateAssetColorLabelApi(assetId, colorLabel));
        const next = ticket ? await ticket.next : null;
        if (manualMarkRequestVersionRef.current.get(key) === requestVersion) {
          if (ticket) markAdvanceRef.current(ticket.id, ticket.revision, ticket.queryKey, next, ticket.nextIndex);
          if (assetQuery.filter.colorLabels.length > 0 || assetQuery.filter.unlabeledOnly)
            requestDataRefresh(true);
        }
      } catch (reason) {
        if (manualMarkRequestVersionRef.current.get(key) === requestVersion) {
          applyAssetMarkUpdate(assetId, { colorLabel: previous });
        }
        setError(messageFrom(reason));
      }
    },
    [
      applyAssetMarkUpdate,
      assetQuery.filter.colorLabels.length,
      assetQuery.filter.unlabeledOnly,
      markTicket,
      queueManualMark,
      requestDataRefresh,
    ],
  );

  async function editAssetRatingForSelection(assetId: number, rating: number) {
    if (workflowTool !== null) {
      await editAssetRating(assetId, rating);
      return;
    }
    if (
      selectedAssetIds.length > 0 &&
      (viewMode === "single" || selectedAssetIds.includes(assetId))
    ) {
      if (selectionVisibility.ready && scopedSelectedIds.length > 0) {
        setRatingConfirmation({
          ids: [...scopedSelectedIds],
          rating,
          includesHidden: selectionVisibility.includeHidden,
        });
      }
      return;
    }
    await editAssetRating(assetId, rating, true);
  }

  async function editAssetColorLabelForSelection(
    assetId: number,
    colorLabel: ManualColorLabel | null,
  ) {
    if (workflowTool !== null) {
      await editAssetColorLabel(assetId, colorLabel);
      return;
    }
    const targetIds =
      (viewMode === "single" && selectedAssetIds.length > 0) || selectedAssetIds.includes(assetId)
        ? scopedSelectedIds
        : [assetId];
    if (!selectedAssetIds.length && targetIds.length === 1) {
      await editAssetColorLabel(assetId, colorLabel, true);
      return;
    }
    await updateAssetColors(targetIds, colorLabel);
  }

  const updateAssetColors = useCallback(
    async (ids: number[], colorLabel: ManualColorLabel | null) => {
      for (let index = 0; index < ids.length; index += 8) {
        await Promise.all(
          ids.slice(index, index + 8).map((id) => editAssetColorLabel(id, colorLabel)),
        );
      }
    },
    [editAssetColorLabel],
  );

  async function toggleFavorite(assetId: number) {
    const wasFavorite = favoriteAssetIds.has(assetId);
    setFavoriteAssetIds((current) => {
      const next = new Set(current);
      if (wasFavorite) next.delete(assetId);
      else next.add(assetId);
      return next;
    });
    try {
      await setAssetFavorite(assetId, !wasFavorite);
    } catch (reason) {
      setFavoriteAssetIds((current) => {
        const next = new Set(current);
        if (wasFavorite) next.add(assetId);
        else next.delete(assetId);
        return next;
      });
      setError(messageFrom(reason));
      return;
    }
    try {
      await refreshCollectionNavigation();
      if (filter.favoriteOnly) requestDataRefresh(true);
    } catch (reason) {
      setError(messageFrom(reason));
    }
  }

  /**
   * The mark shortcuts toggle, so they have to read the mark the user is
   * actually looking at.  The grid list alone is not enough: the focused asset
   * can live only in the preview strip, in the detail panel or in the snapshot
   * taken when it was opened, and an optimistic update that misses the grid
   * list would make a second press re-apply the mark instead of clearing it.
   * `assetOverrides` carries both the optimistic and the server-confirmed mark,
   * so it wins over every list that was fetched earlier.
   */
  const resolveAssetMark = useCallback((assetId: number) => {
    const override = assetOverridesRef.current.get(assetId);
    const asset =
      assetsRef.current.find((item) => item.id === assetId) ??
      previewStripEntriesRef.current.find((entry) => entry.asset.id === assetId)?.asset ??
      (detailAssetRef.current?.id === assetId ? detailAssetRef.current : null) ??
      (activeAssetSnapshotRef.current?.id === assetId ? activeAssetSnapshotRef.current : null);
    return {
      rating: override?.rating ?? asset?.rating ?? 0,
      colorLabel: (override?.colorLabel ?? asset?.colorLabel ?? null) as ManualColorLabel | null,
    };
  }, []);

  const toggleAssetRatingForSelection = useCallback(
    async (assetId: number, rating: number) => {
      if (
        selectedAssetIds.length &&
        (viewMode === "single" || selectedAssetIds.includes(assetId))
      ) {
        if (!scopedSelectedIds.length) return;
        setRatingConfirmation({
          ids: [...scopedSelectedIds],
          rating,
          includesHidden: selectionVisibility.includeHidden,
        });
        return;
      }
      const nextRating = resolveAssetMark(assetId).rating === rating ? 0 : rating;
      await editAssetRating(assetId, nextRating, true);
    },
    [
      editAssetRating,
      resolveAssetMark,
      selectedAssetIds,
      scopedSelectedIds,
      selectionVisibility.includeHidden,
      viewMode,
    ],
  );

  const toggleAssetColorLabelForSelection = useCallback(
    async (assetId: number, colorLabel: ManualColorLabel) => {
      const targetIds = selectedAssetIds.includes(assetId) ? scopedSelectedIds : [assetId];
      const shouldClear = targetIds.every(
        (targetId) => resolveAssetMark(targetId).colorLabel === colorLabel,
      );
      const nextColorLabel = shouldClear ? null : colorLabel;
      if (!selectedAssetIds.length) {
        await editAssetColorLabel(assetId, nextColorLabel, true);
        return;
      }
      await updateAssetColors(targetIds, nextColorLabel);
    },
    [editAssetColorLabel, updateAssetColors, resolveAssetMark, selectedAssetIds, scopedSelectedIds],
  );

  async function editClassification(assetId: number, field: string, value: string | string[]) {
    try {
      applyDetailUpdate(await updateClassificationOverride(assetId, field, value));
      requestDataRefresh(true);
    } catch (reason) {
      setError(messageFrom(reason));
    }
  }

  async function editTagOverride(assetId: number, tagId: string, state: "add" | "remove") {
    try {
      applyDetailUpdate(await updateTagOverride(assetId, tagId, state));
      requestDataRefresh(true);
    } catch (reason) {
      setError(messageFrom(reason));
    }
  }

  async function restoreClassification(assetId: number, field?: string) {
    try {
      applyDetailUpdate(await restoreAutoClassification(assetId, field));
      requestDataRefresh(true);
    } catch (reason) {
      setError(messageFrom(reason));
    }
  }

  async function applyBatchClassification() {
    const targetAssetIds = batchEditorAssetIds ?? scopedSelectedIds;
    if (!batchValue.length || !targetAssetIds.length) return;
    try {
      await batchUpdateClassification(
        targetAssetIds,
        batchField,
        batchField === "dominant_color_category" ? batchValue : batchValue[0],
      );
      setBatchEditorOpen(false);
      setBatchEditorAssetIds(null);
      setBatchValue([]);
      requestDataRefresh(true);
    } catch (reason) {
      setError(messageFrom(reason));
    }
  }

  async function requestSemanticControl(action: "pause" | "resume" | "cancel") {
    const progress = semanticProgressRef.current;
    if (
      !progress ||
      progress.status === "cancelling" ||
      isTerminalSemanticStatus(progress.status) ||
      semanticControlRequestRef.current !== null
    ) {
      return;
    }
    const jobId = progress.jobId;
    const token = semanticControlTokenRef.current + 1;
    semanticControlTokenRef.current = token;
    semanticControlRequestRef.current = { jobId, token };
    setSemanticControlBusy(true);
    try {
      const result =
        action === "pause"
          ? await pauseSemanticAnalysis(jobId)
          : action === "resume"
            ? await resumeSemanticAnalysis(jobId)
            : await cancelSemanticAnalysis(jobId);
      const request = semanticControlRequestRef.current;
      if (
        !request ||
        request.jobId !== jobId ||
        request.token !== token ||
        semanticJobIdRef.current !== jobId
      ) {
        return;
      }
      semanticProgressRevisionRef.current += 1;
      semanticControlRequestRef.current = null;
      setSemanticControlBusy(false);
      if (!result.accepted) {
        setError("语义任务已经结束，无法修改。");
        return;
      }
      const current = semanticProgressRef.current;
      if (!current || current.jobId !== jobId || isTerminalSemanticStatus(current.status)) {
        return;
      }
      const nextStatus =
        action === "pause" ? "paused" : action === "resume" ? "running" : "cancelling";
      const nextProgress = { ...current, status: nextStatus };
      semanticProgressRef.current = nextProgress;
      setSemanticProgress(nextProgress);
    } catch (reason) {
      if (
        semanticControlRequestRef.current?.jobId !== jobId ||
        semanticControlRequestRef.current.token !== token
      ) {
        return;
      }
      semanticControlRequestRef.current = null;
      setSemanticControlBusy(false);
      setError(messageFrom(reason));
    }
  }

  async function pauseOrResumeSemantic() {
    const progress = semanticProgressRef.current;
    if (!progress || isTerminalSemanticStatus(progress.status)) return;
    await requestSemanticControl(
      progress.status === "paused" || progress.status === "interrupted" ? "resume" : "pause",
    );
  }

  async function cancelSemantic() {
    await requestSemanticControl("cancel");
  }

  function selectLibrary(id: number) {
    cancelFullSelectionRequest();
    allSourceActiveRef.current = false;
    setAllSourceActive(false);
    setAssetQuery((current) =>
      updateAssetQueryBrowseRoot(
        { ...current, filter: emptyAssetFilter },
        { kind: "source", libraryId: id },
      ),
    );
    setActiveAssetId(null);
    setActiveAssetSnapshot(null);
    setDetailAsset(null);
    setSelectionAnchorId(null);
    setSelectedAssetIds([]);
    setWorkspaceMode("library");
    setWorkflowTool(null);
  }

  function selectFavoriteSource() {
    cancelFullSelectionRequest();
    allSourceActiveRef.current = false;
    setAllSourceActive(false);
    setWorkflowTool(null);
    setActiveAssetId(null);
    setActiveAssetSnapshot(null);
    setDetailAsset(null);
    setSelectionAnchorId(null);
    setSelectedAssetIds([]);
    setAssetQuery((current) => updateAssetQueryBrowseRoot(current, { kind: "favorites" }));
  }

  function selectCollectionSource(collectionId: number) {
    cancelFullSelectionRequest();
    allSourceActiveRef.current = false;
    setAllSourceActive(false);
    setWorkflowTool(null);
    setActiveAssetId(null);
    setActiveAssetSnapshot(null);
    setDetailAsset(null);
    setSelectionAnchorId(null);
    setSelectedAssetIds([]);
    setAssetQuery((current) =>
      updateAssetQueryBrowseRoot(current, { kind: "collection", collectionId }),
    );
  }

  function selectAllSource() {
    cancelFullSelectionRequest();
    allSourceActiveRef.current = true;
    setAllSourceActive(true);
    setWorkflowTool(null);
    setWorkspaceMode("library");
    setActiveAssetId(null);
    setActiveAssetSnapshot(null);
    setDetailAsset(null);
    setSelectionAnchorId(null);
    setSelectedAssetIds([]);
    setAssetQuery((current) => updateAssetQueryBrowseRoot(current, { kind: "all" }));
  }

  function showLocateNotice(text: string) {
    setLocateNotice(text);
    if (locateNoticeTimerRef.current !== null) window.clearTimeout(locateNoticeTimerRef.current);
    locateNoticeTimerRef.current = window.setTimeout(() => {
      locateNoticeTimerRef.current = null;
      setLocateNotice(null);
    }, 8000);
  }

  async function locateActiveAssetInLibrary() {
    const asset = activeAsset;
    if (!asset) return;
    const library = libraries.find((item) => item.id === asset.libraryId) ?? null;
    const sourceLabel = library ? `${library.name} / ${asset.relativePath}` : asset.relativePath;
    const targetQuery = updateAssetQueryBrowseRoot(assetQuery, {
      kind: "source",
      libraryId: asset.libraryId,
    });
    let position: number | null = null;
    try {
      position = await fetchAssetPosition(
        assetQueryFromV1({ ...targetQuery, page: 1, pageSize: 1 }),
        asset.id,
      );
    } catch (reason: unknown) {
      if (activeAssetIdRef.current === asset.id) setError(messageFrom(reason));
      return;
    }
    if (activeAssetIdRef.current !== asset.id) return;
    pendingLocatePositionRef.current = position;
    cancelFullSelectionRequest();
    allSourceActiveRef.current = false;
    setAllSourceActive(false);
    setWorkflowTool(null);
    setWorkspaceMode("library");
    setSelectionAnchorId(null);
    setAssetQuery(targetQuery);
    setActiveAssetId(asset.id);
    setActiveAssetSnapshot(asset);
    setDetailAsset(asset);
    showLocateNotice(
      position === null
        ? `已切换到 ${sourceLabel}；该照片不满足当前筛选条件`
        : `已定位：${sourceLabel}`,
    );
  }

  async function createSidebarCollection(name: string, parentCollectionId: number | null) {
    try {
      const created = await createCollection(name, "", parentCollectionId);
      const [nextCollections, nextBrowseNodes] = await Promise.all([
        fetchCollections(),
        fetchBrowseNodes().catch(() => null),
      ]);
      setCollections(nextCollections);
      if (nextBrowseNodes) setBrowseNodes(nextBrowseNodes);
      selectCollectionSource(created.id);
    } catch (reason) {
      setError(messageFrom(reason));
    }
  }

  async function refreshCollectionNavigation() {
    const [nextCollections, nextBrowseNodes, nextFavoriteIds] = await Promise.all([
      fetchCollections(),
      // A failing tree request must not block the collection list, which the
      // sidebar falls back to.
      fetchBrowseNodes().catch(() => null),
      currentLibraryId !== null ? fetchFavoriteAssetIds(currentLibraryId) : Promise.resolve([]),
    ]);
    setCollections(nextCollections);
    if (nextBrowseNodes) setBrowseNodes(nextBrowseNodes);
    setFavoriteAssetIds(new Set(nextFavoriteIds));
  }

  async function submitCollectionDialog(submission: CollectionDialogSubmission) {
    setCollectionOperationBusy(true);
    try {
      if (submission.kind === "add-assets") {
        await addAssetsToCollections(submission.collectionIds, submission.assetIds);
        if (activeCollection && submission.collectionIds.includes(activeCollection.id)) {
          requestDataRefresh(true);
        }
      } else if (submission.kind === "move-assets") {
        await moveAssetsBetweenCollections(
          submission.sourceCollectionId,
          submission.targetCollectionId,
          submission.assetIds,
        );
        cancelFullSelectionRequest();
        const movedAssetIds = new Set(submission.assetIds);
        setSelectedAssetIds((current) => current.filter((assetId) => !movedAssetIds.has(assetId)));
        if (selectionAnchorId !== null && movedAssetIds.has(selectionAnchorId)) {
          setSelectionAnchorId(null);
        }
        requestDataRefresh(true);
      } else if (submission.kind === "rename") {
        await renameCollection(submission.collectionId, submission.name);
      } else if (submission.kind === "move-collection") {
        await moveCollection(submission.collectionId, submission.parentCollectionId);
      } else {
        const leavesActiveCollection =
          filter.collectionId !== null &&
          (filter.collectionId === submission.collectionId ||
            (submission.mode === "deleteSubtree" &&
              isCollectionDescendant(filter.collectionId, submission.collectionId, collections)));
        await deleteCollection(submission.collectionId, submission.mode);
        if (leavesActiveCollection) {
          setAssetQuery((current) =>
            updateAssetQueryBrowseRoot(
              current,
              current.libraryId === null
                ? { kind: "all" }
                : { kind: "source", libraryId: current.libraryId },
            ),
          );
        }
      }
      await refreshCollectionNavigation();
      if (filter.excludedCollectionId != null) requestDataRefresh(true);
      setCollectionDialogRequest(null);
    } catch (reason) {
      setError(messageFrom(reason));
    } finally {
      setCollectionOperationBusy(false);
    }
  }

  async function removeSelectionFromCurrentCollection(assetIds = scopedSelectedIds) {
    if (!activeCollection || !canRemoveFromCurrentCollection || assetIds.length === 0) {
      return;
    }
    setCollectionOperationBusy(true);
    try {
      await removeAssetsFromCollection(activeCollection.id, assetIds);
      cancelFullSelectionRequest();
      const removedAssetIds = new Set(assetIds);
      setSelectedAssetIds((current) => current.filter((assetId) => !removedAssetIds.has(assetId)));
      if (selectionAnchorId !== null && removedAssetIds.has(selectionAnchorId)) {
        setSelectionAnchorId(null);
      }
      await refreshCollectionNavigation();
      requestDataRefresh(true);
    } catch (reason) {
      setError(messageFrom(reason));
    } finally {
      setCollectionOperationBusy(false);
    }
  }

  function openWorkflowTool(tool: WorkflowTool, scope?: AssetActionScope) {
    setWorkspaceMode("library");
    if (scope) {
      setWorkflowAssetScope(scope);
      setWorkflowTool(tool);
      return;
    }
    setWorkflowAssetScope(null);
    setWorkflowTool((current) => (current === tool ? null : tool));
  }

  const closeWorkflowTool = useCallback((restoreSearchFocus = false) => {
    setWorkflowTool(null);
    setWorkflowAssetScope(null);
    if (restoreSearchFocus) {
      window.requestAnimationFrame(() => aiSearchTriggerRef.current?.focus());
    }
  }, []);

  const focusAsset = useCallback((asset: AssetListItem, resultIndex?: number) => {
    markNavigationRevisionRef.current += 1;
    if (resultIndex !== undefined) activeAssetIndexRef.current = resultIndex;
    else if (activeAssetIdRef.current !== asset.id) activeAssetIndexRef.current = null;
    setActiveAssetId(asset.id);
    setActiveAssetSnapshot(asset);
    setDetailAsset(asset);
  }, []);

  const openAssetContextMenu = useCallback(
    (asset: AssetListItem, event: React.MouseEvent<HTMLElement>) => {
      event.preventDefault();
      event.stopPropagation();
      if (selectingAllMatches || fullSelectionInFlightRef.current) return;
      const trigger =
        event.currentTarget instanceof HTMLButtonElement
          ? event.currentTarget
          : event.currentTarget.querySelector<HTMLButtonElement>(".asset-card");
      if (!trigger) return;
      const wasSelected = selectedAssetIds.includes(asset.id);
      if (wasSelected && !selectionVisibility.ready) return;
      setAssetContextMenu({
        asset,
        assetIds: assetContextActionIds(asset.id, scopedSelectedIds),
        point: { x: event.clientX, y: event.clientY },
        trigger,
        wasSelected,
      });
    },
    [selectedAssetIds, scopedSelectedIds, selectionVisibility.ready, selectingAllMatches],
  );

  const closeAssetContextMenu = useCallback(
    (restoreFocus = false) => {
      const trigger = assetContextMenu?.trigger;
      setAssetContextMenu(null);
      if (restoreFocus && trigger) {
        window.requestAnimationFrame(() => trigger.focus({ preventScroll: true }));
      }
    },
    [assetContextMenu],
  );

  const loadPreviewStrip = useCallback(
    (asset: AssetListItem, resultIndex?: number, options: PreviewStripWindowOptions = {}) => {
      const generation = ++previewWindowGenerationRef.current;
      previewNavigationGenerationRef.current += 1;
      const requestQueryKey = selectionQueryKeyRef.current;
      const requestRefreshKey = refreshKeyRef.current;
      const requestGroupBy = groupByRef.current;
      const requestLayoutKey = JSON.stringify([
        requestGroupBy,
        previewStripViewportRef.current.width,
        previewStripViewportRef.current.pitch,
      ]);
      const query = assetQueryFromV1({ ...assetQueryRef.current, page: 1, pageSize: PAGE_SIZE });
      const primaryAssets = assetsRef.current;
      const primaryIndex = primaryAssets.findIndex((item) => item.id === asset.id);
      const activeResultIndex = resultIndex ?? (primaryIndex >= 0 ? primaryIndex : undefined);
      const existingBaseEntry = previewStripEntriesRef.current.find(
        (entry) => entry.asset.id === asset.id,
      );
      const basePosition =
        activeResultIndex ??
        existingBaseEntry?.position ??
        (activeAssetIdRef.current === asset.id ? (currentPreviewPositionRef.current ?? 0) : 0);
      const windowPosition = options.windowPosition ?? basePosition;
      if (!options.preserveCurrentPosition) currentPreviewPositionRef.current = basePosition;
      const baseEntry = { asset, position: basePosition, resultIndex: activeResultIndex ?? null };
      const radius = previewStripRadius(previewStripViewportRef.current);
      const canUseIndexedPages =
        activeResultIndex !== undefined && requestGroupBy === "none" && assetTotalRef.current > 0;
      const initialEntries = previewStripEntriesRef.current.filter(
        (entry) =>
          options.preserveCurrentPosition || Math.abs(entry.position - windowPosition) <= radius,
      );
      const initialById = new Map(initialEntries.map((entry) => [entry.asset.id, entry]));
      initialById.set(asset.id, baseEntry);
      replacePreviewStripEntries(
        Array.from(initialById.values()).sort((left, right) => left.position - right.position),
      );

      const isCurrentWindow = () =>
        generation === previewWindowGenerationRef.current &&
        requestQueryKey === selectionQueryKeyRef.current &&
        requestRefreshKey === refreshKeyRef.current &&
        requestLayoutKey ===
          JSON.stringify([
            groupByRef.current,
            previewStripViewportRef.current.width,
            previewStripViewportRef.current.pitch,
          ]);

      const loadIndexedWindow = async (indexedPosition: number) => {
        // A window can be requested around a filmstrip thumb target far away
        // from the active photo; fetch around that target in one round trip
        // instead of around the active index (whose pages would then be
        // filtered out by the window range below).
        const fetchCenter = options.windowPosition ?? indexedPosition;
        const start = Math.max(0, fetchCenter - radius);
        const end = Math.min(assetTotalRef.current - 1, fetchCenter + radius);
        const firstPage = Math.floor(start / PAGE_SIZE) + 1;
        const lastPage = Math.floor(end / PAGE_SIZE) + 1;
        const pageNumbers = Array.from(
          { length: lastPage - firstPage + 1 },
          (_, index) => firstPage + index,
        );
        const cacheKey = JSON.stringify([requestQueryKey, requestRefreshKey, requestGroupBy]);
        for (const existingKey of previewStripPagesRef.current.keys()) {
          if (existingKey !== cacheKey) previewStripPagesRef.current.delete(existingKey);
        }
        const cachedPages = previewStripPagesRef.current.get(cacheKey) ?? new Map();
        previewStripPagesRef.current.set(cacheKey, cachedPages);

        if (pageNumbers.includes(1) && !cachedPages.has(1) && primaryAssets.length > 0) {
          cachedPages.set(
            1,
            primaryAssets.map((item, index) => ({
              asset: item,
              position: index,
              resultIndex: index,
            })),
          );
        }

        const uncachedPages = pageNumbers.filter((page) => !cachedPages.has(page));
        const loadedPages = await Promise.all(
          uncachedPages.map(async (page) => {
            const result = await requestAssetPage(
              { ...assetQueryRef.current, page, pageSize: PAGE_SIZE },
              0,
              requestRefreshKey,
            );
            const pageStart = (page - 1) * PAGE_SIZE;
            return [
              page,
              result.items.map((item, index) => ({
                asset: item,
                position: pageStart + index,
                resultIndex: pageStart + index,
              })),
            ] as const;
          }),
        );
        // Pages are keyed by query and stay valid even when a newer window
        // request supersedes this one mid-scrub; cache them first so a
        // superseded fetch still fills the cache instead of being dropped
        // whole and leaving the thumb parked on a gap that never loads.
        for (const [page, entries] of loadedPages) cachedPages.set(page, entries);
        if (!isCurrentWindow()) return;

        const keepPages = new Set(pageNumbers);
        for (const page of cachedPages.keys()) {
          if (!keepPages.has(page)) cachedPages.delete(page);
        }
        const activePosition =
          options.windowPosition ?? currentPreviewPositionRef.current ?? indexedPosition;
        const activeRadius = previewStripRadius(previewStripViewportRef.current);
        const activeStart = Math.max(0, activePosition - activeRadius);
        const activeEnd = Math.min(assetTotalRef.current - 1, activePosition + activeRadius);
        const byId = new Map<number, PreviewStripEntry>();
        for (const page of cachedPages.values()) {
          for (const entry of page) {
            if (entry.position >= activeStart && entry.position <= activeEnd) {
              byId.set(entry.asset.id, entry);
            }
          }
        }
        for (const entry of previewStripEntriesRef.current) {
          if (entry.position >= activeStart && entry.position <= activeEnd) {
            byId.set(entry.asset.id, entry);
          }
        }
        if (activeAssetIdRef.current === asset.id) byId.set(asset.id, baseEntry);
        replacePreviewStripEntries(
          Array.from(byId.values()).sort((left, right) => left.position - right.position),
        );
      };

      const loadNeighborWindow = async () => {
        const loadSide = async (direction: "next" | "previous") => {
          const sign = direction === "next" ? 1 : -1;
          const entries: PreviewStripEntry[] = [];
          let cursor = asset;
          for (let step = 1; step <= radius; step += 1) {
            if (!isCurrentWindow()) return direction === "previous" ? entries.reverse() : entries;
            const primaryNeighbor =
              primaryIndex >= 0 ? primaryAssets[primaryIndex + sign * step] : undefined;
            const neighbor =
              primaryNeighbor ?? (await fetchAssetNeighbor(query, cursor.id, direction));
            if (!neighbor) break;
            entries.push({
              asset: neighbor,
              position: basePosition + sign * step,
              resultIndex: null,
            });
            cursor = neighbor;
          }
          return direction === "previous" ? entries.reverse() : entries;
        };
        const [previous, next] = await Promise.all([loadSide("previous"), loadSide("next")]);
        if (!isCurrentWindow()) return;
        const byId = new Map<number, PreviewStripEntry>();
        for (const entry of [...previewStripEntriesRef.current, ...previous, baseEntry, ...next]) {
          byId.set(entry.asset.id, entry);
        }
        const activePosition =
          options.windowPosition ?? currentPreviewPositionRef.current ?? basePosition;
        replacePreviewStripEntries(
          Array.from(byId.values())
            .filter((entry) => Math.abs(entry.position - activePosition) <= radius)
            .sort((left, right) => left.position - right.position),
        );
      };

      void (canUseIndexedPages ? loadIndexedWindow(activeResultIndex) : loadNeighborWindow()).catch(
        (reason: unknown) => {
          if (isCurrentWindow()) setError(messageFrom(reason));
        },
      );
    },
    [replacePreviewStripEntries],
  );

  const changeView = useCallback(
    (next: ViewMode) => {
      markNavigationRevisionRef.current += 1;
      if (next === "single") captureGridViewportPosition();
      if (next === "single" && workflowTool !== null) closeWorkflowTool(false);
      setViewMode(next);
      window.requestAnimationFrame(() => {
        const focusTarget = document.querySelector<HTMLElement>(
          next === "single" ? ".single-workspace" : ".grid-workspace-results",
        );
        focusTarget?.focus({ preventScroll: true });
      });
      if (next === "single") {
        const nextAsset = activeAsset ?? assets[0] ?? null;
        if (nextAsset) {
          focusAsset(nextAsset, activeAssetIndexRef.current ?? undefined);
          // Default the selection to the photo being shown (see selectPreview).
          loadPreviewStrip(nextAsset, activeAssetIndexRef.current ?? undefined);
        } else {
          setActiveAssetId(null);
          setActiveAssetSnapshot(null);
          setDetailAsset(null);
        }
      } else if (viewMode === "single") {
        // Coming back from single preview has to land the grid on the photo that
        // was on screen, not on the spot the grid held before previewing.
        const fallbackIndex = activeAsset
          ? assets.findIndex((item) => item.id === activeAsset.id)
          : -1;
        const targetIndex =
          activeAssetIndexRef.current ??
          (groupBy === "none" ? currentPreviewPositionRef.current : null) ??
          (fallbackIndex >= 0 ? fallbackIndex : null);
        if (activeAsset && targetIndex !== null && targetIndex >= 0) {
          setVirtualGridScrollTargetIndex(targetIndex);
        }
      }
    },
    [
      activeAsset,
      assets,
      captureGridViewportPosition,
      closeWorkflowTool,
      focusAsset,
      groupBy,
      loadPreviewStrip,
      setSelectionAnchorId,
      viewMode,
      workflowTool,
    ],
  );

  const loadSelectionRange = useCallback(
    async (
      targetId: number,
      targetResultIndex: number | undefined,
      requestGeneration: number,
    ): Promise<number[] | undefined | null> => {
      if (selectionAnchorId === null) return undefined;
      const anchor = selectionAnchorIndexRef.current;
      const anchorIndex =
        anchor?.id === selectionAnchorId
          ? anchor.index
          : assets.findIndex((item) => item.id === selectionAnchorId);
      const targetIndex = targetResultIndex ?? assets.findIndex((item) => item.id === targetId);
      if (anchorIndex < 0 || targetIndex < 0) return undefined;

      const start = Math.min(anchorIndex, targetIndex);
      const end = Math.max(anchorIndex, targetIndex);
      if (anchorIndex < assets.length && targetIndex < assets.length) {
        if (assets[anchorIndex]?.id === selectionAnchorId && assets[targetIndex]?.id === targetId) {
          return assets.slice(start, end + 1).map((item) => item.id);
        }
      }
      if (!currentAssetPageReady) return undefined;

      const requestQueryKey = selectionQueryKeyRef.current;
      const requestAssetGeneration = assetLoadGenerationRef.current;
      const requestRefreshKey = refreshKeyRef.current;
      const expectedTotal = assetTotal;
      const query = assetQueryRef.current;
      const startPage = Math.floor(start / PAGE_SIZE) + 1;
      const endPage = Math.floor(end / PAGE_SIZE) + 1;
      const pageIds = new Map<number, number[]>();
      let nextPage = startPage;
      const isCurrent = () =>
        requestGeneration === rangeSelectionGenerationRef.current &&
        requestQueryKey === selectionQueryKeyRef.current &&
        requestAssetGeneration === assetLoadGenerationRef.current &&
        requestRefreshKey === refreshKeyRef.current;

      const worker = async () => {
        while (nextPage <= endPage) {
          const page = nextPage;
          nextPage += 1;
          const result = await requestAssetPage(
            { ...query, page, pageSize: PAGE_SIZE },
            0,
            requestRefreshKey,
          );
          if (!isCurrent()) return;
          const expectedPageItems = Math.min(PAGE_SIZE, expectedTotal - (page - 1) * PAGE_SIZE);
          if (
            result.total !== expectedTotal ||
            result.page !== page ||
            result.items.length !== expectedPageItems
          ) {
            throw new Error("列表已变化，无法确定所选范围，请重试。");
          }
          pageIds.set(
            page,
            result.items.map((item) => item.id),
          );
        }
      };

      try {
        await Promise.all(Array.from({ length: Math.min(4, endPage - startPage + 1) }, worker));
        if (!isCurrent()) return null;
        const orderedIds: number[] = [];
        for (let page = startPage; page <= endPage; page += 1) {
          const ids = pageIds.get(page);
          if (!ids) throw new Error("无法读取所选范围中的全部图片，请重试。");
          orderedIds.push(...ids);
        }
        const rangeStart = start - (startPage - 1) * PAGE_SIZE;
        const anchorOffset = anchorIndex - (startPage - 1) * PAGE_SIZE;
        const targetOffset = targetIndex - (startPage - 1) * PAGE_SIZE;
        if (
          orderedIds[anchorOffset] !== selectionAnchorId ||
          orderedIds[targetOffset] !== targetId
        ) {
          throw new Error("列表顺序已变化，无法确定所选范围，请重试。");
        }
        const range = orderedIds.slice(rangeStart, rangeStart + end - start + 1);
        if (range.length !== end - start + 1) {
          throw new Error("无法读取所选范围中的全部图片，请重试。");
        }
        return range;
      } catch (reason) {
        if (isCurrent()) {
          rangeSelectionGenerationRef.current += 1;
          setError(messageFrom(reason));
        }
        return null;
      }
    },
    [assetTotal, assets, currentAssetPageReady, selectionAnchorId],
  );

  const selectRangeAt = useCallback(
    (assetId: number, resultIndex?: number) => {
      const requestGeneration = ++rangeSelectionGenerationRef.current;
      void loadSelectionRange(assetId, resultIndex, requestGeneration).then((range) => {
        if (requestGeneration !== rangeSelectionGenerationRef.current || range === null) return;
        if (range) {
          setSelectedAssetIds(range);
        } else {
          setSelectionAnchorId(assetId, resultIndex);
          setSelectedAssetIds([assetId]);
        }
      });
    },
    [loadSelectionRange, setSelectionAnchorId],
  );

  function selectAsset(asset: AssetListItem, modifiers: SelectionModifiers = {}) {
    focusAsset(asset, modifiers.resultIndex);
    if (modifiers.shiftKey) {
      cancelFullSelectionRequest();
      selectRangeAt(asset.id, modifiers.resultIndex);
      return;
    }
    if (modifiers.ctrlKey || modifiers.metaKey) {
      cancelFullSelectionRequest();
      setSelectionAnchorId(asset.id, modifiers.resultIndex);
      setSelectedAssetIds((current) =>
        current.includes(asset.id)
          ? current.filter((id) => id !== asset.id)
          : [...current, asset.id],
      );
      return;
    }
    cancelFullSelectionRequest();
    setSelectionAnchorId(asset.id, modifiers.resultIndex);
  }

  function selectWorkflowAsset(assetId: number) {
    // Workflow result clicks change the focused asset, not the user's explicit
    // selection. This keeps the current AssetScope intact while the DetailPanel
    // follows the review result.
    setActiveAssetId(assetId);
    const resultIndex = assetsRef.current.findIndex((item) => item.id === assetId);
    const asset = resultIndex >= 0 ? assetsRef.current[resultIndex] : undefined;
    activeAssetIndexRef.current = resultIndex >= 0 ? resultIndex : null;
    if (asset) {
      setActiveAssetSnapshot(asset);
      setDetailAsset(asset);
    }
    setSelectionAnchorId(assetId, resultIndex >= 0 ? resultIndex : undefined);
  }

  async function openWorkflowAsset(assetId: number) {
    setWorkspaceMode("library");
    setWorkflowTool(null);
    setViewMode("grid");
    setActiveAssetId(assetId);
    const knownAsset = assetsRef.current.find((asset) => asset.id === assetId);
    setActiveAssetSnapshot(knownAsset ?? null);
    setDetailAsset(knownAsset ?? null);
    setSelectionAnchorId(assetId);

    let resultIndex = assetsRef.current.findIndex((asset) => asset.id === assetId);
    let found = resultIndex >= 0;
    let pagesLoaded = 0;
    while (!found && hasMoreAssetsRef.current && pagesLoaded < 64) {
      const page = nextAssetPageRef.current;
      const pageItems = await loadMoreAssets();
      pagesLoaded += 1;
      const localIndex = pageItems.findIndex((asset) => asset.id === assetId);
      found = localIndex >= 0;
      if (found) resultIndex = (page - 1) * PAGE_SIZE + localIndex;
      if (pageItems.length === 0) break;
    }

    if (!found) {
      try {
        const detail = await fetchAssetDetail(assetId);
        if (detail) {
          setAssets((current) =>
            current.some((asset) => asset.id === detail.id) ? current : [...current, detail],
          );
        }
      } catch (reason) {
        setError(messageFrom(reason));
      }
    }
    if (resultIndex >= 0) {
      activeAssetIndexRef.current = resultIndex;
      setSelectionAnchorId(assetId, resultIndex);
      setVirtualGridScrollTargetIndex(resultIndex);
    }
  }

  function toggleAssetSelectionById(assetId: number, modifiers: SelectionModifiers = {}) {
    markNavigationRevisionRef.current += 1;
    cancelFullSelectionRequest();
    if (modifiers.resultIndex !== undefined) activeAssetIndexRef.current = modifiers.resultIndex;
    setActiveAssetId(assetId);
    const asset = assetsRef.current.find((item) => item.id === assetId);
    if (asset) {
      setActiveAssetSnapshot(asset);
      setDetailAsset(asset);
    }
    if (modifiers.shiftKey) {
      selectRangeAt(assetId, modifiers.resultIndex);
      return;
    }
    setSelectionAnchorId(assetId, modifiers.resultIndex);
    setSelectedAssetIds((current) =>
      current.includes(assetId) ? current.filter((id) => id !== assetId) : [...current, assetId],
    );
  }

  function toggleAssetSelection(asset: AssetListItem, modifiers: SelectionModifiers = {}) {
    toggleAssetSelectionById(asset.id, modifiers);
  }

  const toggleAssetSelectionOnlyById = useCallback(
    (assetId: number, modifiers: SelectionModifiers = {}) => {
      markNavigationRevisionRef.current += 1;
      cancelFullSelectionRequest();
      if (modifiers.shiftKey) {
        selectRangeAt(assetId, modifiers.resultIndex);
        return;
      }
      setSelectionAnchorId(assetId, modifiers.resultIndex);
      setSelectedAssetIds((current) =>
        current.includes(assetId) ? current.filter((id) => id !== assetId) : [...current, assetId],
      );
    },
    [cancelFullSelectionRequest, selectRangeAt, setSelectionAnchorId],
  );

  const toggleAssetSelectionOnly = useCallback(
    (asset: AssetListItem, modifiers: SelectionModifiers = {}) => {
      toggleAssetSelectionOnlyById(asset.id, modifiers);
    },
    [toggleAssetSelectionOnlyById],
  );

  async function selectAllMatchingAssets() {
    if (
      fullSelectionInFlightRef.current ||
      selectingAllMatches ||
      loading ||
      searchPending ||
      !browseRootActive ||
      assetTotal === 0
    ) {
      return;
    }

    const requestGeneration = fullSelectionRequestGenerationRef.current + 1;
    fullSelectionRequestGenerationRef.current = requestGeneration;
    fullSelectionInFlightRef.current = true;
    const requestQueryKey = selectionQueryKeyRef.current;
    const requestAssetGeneration = assetLoadGenerationRef.current;
    const requestRefreshKey = refreshKeyRef.current;
    const query = assetQueryRef.current;
    const pageSize = FULL_SELECTION_PAGE_SIZE;
    const isCurrentRequest = () =>
      requestGeneration === fullSelectionRequestGenerationRef.current &&
      requestQueryKey === selectionQueryKeyRef.current &&
      requestAssetGeneration === assetLoadGenerationRef.current &&
      requestRefreshKey === refreshKeyRef.current;

    setSelectingAllMatches(true);
    setError(null);
    try {
      const firstPage = await requestAssetPage(
        { ...query, page: 1, pageSize },
        0,
        requestRefreshKey,
      );
      if (!isCurrentRequest()) return;

      const expectedTotal = firstPage.total;
      const assetIds = firstPage.items.map((item) => item.id);
      if (expectedTotal === 0 || firstPage.items.length === 0) {
        throw new Error("查询结果在全选期间发生变化，请重试。");
      }

      const pageCount = Math.ceil(expectedTotal / pageSize);
      for (let page = 2; page <= pageCount; page += 1) {
        const result = await requestAssetPage({ ...query, page, pageSize }, 2, requestRefreshKey);
        if (!isCurrentRequest()) return;
        if (result.total !== expectedTotal) {
          throw new Error("查询结果在全选期间发生变化，请重试。");
        }
        if (result.items.length === 0) break;
        assetIds.push(...result.items.map((item) => item.id));
      }

      if (!isCurrentRequest()) return;
      const uniqueAssetIds = stableAssetIds(assetIds);
      if (uniqueAssetIds.length !== expectedTotal) {
        throw new Error("无法选择全部匹配结果：列表已变化，请重试。");
      }
      setSelectedAssetIds((current) => stableAssetIds([...current, ...uniqueAssetIds]));
      setSelectionAnchorId(uniqueAssetIds[uniqueAssetIds.length - 1] ?? null, expectedTotal - 1);
    } catch (reason) {
      if (isCurrentRequest()) setError(messageFrom(reason));
    } finally {
      if (requestGeneration === fullSelectionRequestGenerationRef.current) {
        fullSelectionInFlightRef.current = false;
        setSelectingAllMatches(false);
      }
    }
  }

  const openSinglePreview = useCallback(
    (asset: AssetListItem, resultIndex?: number) => {
      captureGridViewportPosition();
      focusAsset(asset, resultIndex);
      loadPreviewStrip(asset, resultIndex ?? activeAssetIndexRef.current ?? undefined);
      setViewMode("single");
      window.requestAnimationFrame(() => {
        document.querySelector<HTMLElement>(".single-workspace")?.focus({ preventScroll: true });
      });
    },
    [captureGridViewportPosition, focusAsset, loadPreviewStrip],
  );

  useEffect(() => {
    if (viewMode !== "single" || !currentAssetPageReady || !activeAsset) return;
    if (previewStripEntriesRef.current.some((entry) => entry.asset.id === activeAsset.id)) return;
    loadPreviewStrip(activeAsset, activeAssetIndexRef.current ?? undefined);
  }, [activeAsset, currentAssetPageReady, loadPreviewStrip, viewMode]);

  useEffect(() => {
    if (!currentAssetPageReady || viewModeRef.current !== "single") return;
    const current = activeAssetRef.current;
    if (current) loadPreviewStrip(current, activeAssetIndexRef.current ?? undefined);
  }, [
    currentAssetPageReady,
    groupBy,
    loadPreviewStrip,
    previewStripViewport.pitch,
    previewStripViewport.width,
  ]);

  const selectPreview = useCallback(
    (asset: AssetListItem, resultIndex?: number) => {
      const entry = previewStripEntriesRef.current.find(
        (candidate) => candidate.asset.id === asset.id,
      );
      const resultPosition = entry?.resultIndex ?? resultIndex;
      const activePosition = entry?.position ?? resultPosition ?? null;
      currentPreviewPositionRef.current = activePosition;
      focusAsset(asset, resultIndex);
      const positions = previewStripEntriesRef.current.map((item) => item.position);
      if (activePosition === null || positions.length === 0) return;
      const firstPosition = Math.min(...positions);
      const lastPosition = Math.max(...positions);
      const navigationOverscan = Math.max(
        PREVIEW_STRIP_OVERSCAN,
        previewStripRadius(previewStripViewportRef.current) - PREVIEW_STRIP_OVERSCAN,
      );
      const approachingFirst = activePosition - firstPosition <= navigationOverscan;
      const approachingLast = lastPosition - activePosition <= navigationOverscan;
      const atKnownFirst = resultPosition === 0;
      const atKnownLast =
        resultPosition !== undefined &&
        assetTotalRef.current > 0 &&
        resultPosition >= assetTotalRef.current - 1;
      if ((approachingFirst && !atKnownFirst) || (approachingLast && !atKnownLast)) {
        loadPreviewStrip(asset, resultPosition);
      }
    },
    [focusAsset, loadPreviewStrip],
  );

  const requestPreviewStripWindow = useCallback(
    (entry: PreviewStripEntry, direction: PreviewStripDirection) => {
      if (
        groupByRef.current === "none" &&
        entry.resultIndex !== null &&
        assetTotalRef.current > 0 &&
        ((direction === "previous" && entry.resultIndex === 0) ||
          (direction === "next" && entry.resultIndex >= assetTotalRef.current - 1))
      ) {
        return;
      }
      loadPreviewStrip(entry.asset, entry.resultIndex ?? undefined, {
        windowPosition: entry.position,
        preserveCurrentPosition: true,
      });
    },
    [loadPreviewStrip],
  );

  // Filmstrip thumb scrubbing: jump the preview window straight to the photo
  // under the thumb instead of walking there one edge-prefetch at a time.
  const requestPreviewStripWindowAt = useCallback(
    (position: number) => {
      const current = activeAssetRef.current;
      if (!current) return;
      const total = assetTotalRef.current;
      const target = total > 0 ? Math.min(Math.max(0, position), total - 1) : Math.max(0, position);
      loadPreviewStrip(current, activeAssetIndexRef.current ?? undefined, {
        windowPosition: target,
        preserveCurrentPosition: true,
      });
    },
    [loadPreviewStrip],
  );

  // Thumb scrubbing is browsing: once the drag settles, the photo under the
  // thumb becomes the photo on screen — same view, selection and detail the
  // grid would show for it. The entry may still be loading behind the thumb,
  // so the attempt trails the drag and retries until the window lands.
  const scrubNavTimerRef = useRef<number | null>(null);
  const scrubNavPendingRef = useRef<number | null>(null);
  const scrubNavRetryRef = useRef(0);
  const requestScrubNavigate = useCallback(
    (position: number) => {
      scrubNavPendingRef.current = position;
      scrubNavRetryRef.current = 0;
      if (scrubNavTimerRef.current !== null) window.clearTimeout(scrubNavTimerRef.current);
      const attempt = () => {
        const target = scrubNavPendingRef.current;
        if (target === null) return;
        const entry = previewStripEntriesRef.current.find((item) => item.position === target);
        if (!entry) {
          if (scrubNavRetryRef.current < 8) {
            scrubNavRetryRef.current += 1;
            scrubNavTimerRef.current = window.setTimeout(attempt, 250);
          } else {
            scrubNavTimerRef.current = null;
          }
          return;
        }
        scrubNavTimerRef.current = null;
        if (activeAssetRef.current?.id !== entry.asset.id) {
          selectPreview(entry.asset, entry.resultIndex ?? undefined);
        }
      };
      scrubNavTimerRef.current = window.setTimeout(attempt, 180);
    },
    [selectPreview],
  );

  const navigatePreview = useCallback(
    (delta: -1 | 1) => {
      if (!activeAsset) return;
      const currentEntry = previewStripEntriesRef.current.find(
        (entry) => entry.asset.id === activeAsset.id,
      );
      const currentPosition =
        currentPreviewPositionRef.current ??
        currentEntry?.position ??
        activeAssetIndexRef.current ??
        assets.findIndex((asset) => asset.id === activeAsset.id);
      const targetPosition = currentPosition + delta;
      const cachedNeighbor = previewStripEntriesRef.current.find(
        (entry) => entry.position === targetPosition,
      );
      if (cachedNeighbor) {
        currentPreviewPositionRef.current = targetPosition;
        selectPreview(cachedNeighbor.asset, cachedNeighbor.resultIndex ?? undefined);
        return;
      }
      const activePrimaryIndex = assets.findIndex((asset) => asset.id === activeAsset.id);
      const primaryNeighbor =
        activePrimaryIndex >= 0 ? assets[activePrimaryIndex + delta] : undefined;
      if (primaryNeighbor) {
        currentPreviewPositionRef.current = targetPosition;
        selectPreview(
          primaryNeighbor,
          activeAssetIndexRef.current === null ? undefined : targetPosition,
        );
        return;
      }
      const requestedAssetId = activeAsset.id;
      const requestedQueryKey = selectionQueryKeyRef.current;
      const requestGeneration = ++previewNavigationGenerationRef.current;
      const resultIndex =
        activeAssetIndexRef.current === null ? null : activeAssetIndexRef.current + delta;
      void fetchAssetNeighbor(
        assetQueryFromV1({ ...assetQueryRef.current, page: 1, pageSize: PAGE_SIZE }),
        requestedAssetId,
        delta > 0 ? "next" : "previous",
      )
        .then((neighbor) => {
          if (
            !neighbor ||
            requestGeneration !== previewNavigationGenerationRef.current ||
            activeAssetIdRef.current !== requestedAssetId ||
            selectionQueryKeyRef.current !== requestedQueryKey
          ) {
            return;
          }
          const entry: PreviewStripEntry = {
            asset: neighbor,
            position: targetPosition,
            resultIndex,
          };
          const radius = previewStripRadius(previewStripViewportRef.current);
          const nextEntries = [
            ...previewStripEntriesRef.current.filter(
              (existing) => Math.abs(existing.position - targetPosition) <= radius,
            ),
            entry,
          ]
            .reduce<PreviewStripEntry[]>((items, current) => {
              if (!items.some((item) => item.asset.id === current.asset.id)) items.push(current);
              return items;
            }, [])
            .filter((existing) => Math.abs(existing.position - targetPosition) <= radius)
            .sort((left, right) => left.position - right.position);
          currentPreviewPositionRef.current = targetPosition;
          replacePreviewStripEntries(nextEntries);
          selectPreview(neighbor, resultIndex ?? undefined);
        })
        .catch((reason: unknown) => setError(messageFrom(reason)));
    },
    [activeAsset, assets, selectPreview, replacePreviewStripEntries],
  );

  markAdvanceRef.current = (id, revision, queryKey, next, nextIndex) => {
    if (!next || !appSettingsRef.current.autoAdvanceAfterMark ||
      viewModeRef.current !== "single" || workspaceModeRef.current !== "library" ||
      workflowToolRef.current !== null || selectedAssetIdsRef.current.length ||
      activeAssetIdRef.current !== id || markNavigationRevisionRef.current !== revision ||
      selectionQueryKeyRef.current !== queryKey) return;
    selectPreview(next, nextIndex);
  };

  async function removeLibraryById(library: LibrarySummary) {
    const confirmed = window.confirm(
      "从 PhotoOrganizer 中移除此图库？\n\n这只会移除 PhotoOrganizer 中的索引、缩略图和分析结果，不会删除或修改磁盘中的任何原始图片。",
    );
    if (!confirmed) return;

    const descendants = descendantLibraries(library.id, libraries);
    const removeDescendants =
      descendants.length > 0 &&
      window.confirm(
        `${library.name || library.sourcePath} 包含 ${descendants.length} 个子图库（包括嵌套子图库）。\n\n` +
          "是否同时移除这些子图库？\n\n确定：移除当前图库和全部子图库。\n取消：仅移除当前图库，保留子图库。",
      );
    const targets = removeDescendants ? [...descendants].reverse().concat(library) : [library];
    const removedIds: number[] = [];
    try {
      for (const target of targets) {
        if (await removeLibrary(target.id)) removedIds.push(target.id);
      }
      const removedSet = new Set(removedIds);
      const remaining = librariesRef.current.filter((item) => !removedSet.has(item.id));
      setLibraries((current) => current.filter((item) => !removedSet.has(item.id)));
      const latestQuery = assetQueryRef.current;
      if (latestQuery.libraryId !== null && removedSet.has(latestQuery.libraryId)) {
        cancelFullSelectionRequest();
        setCurrentLibraryId(remaining[0]?.id ?? null);
        setActiveAssetId(null);
        setActiveAssetSnapshot(null);
        setSelectedAssetIds([]);
        setSelectionAnchorId(null);
        setPage(1);
      }
      requestDataRefresh(true);
    } catch (reason) {
      setError(messageFrom(reason));
      requestDataRefresh(true);
    }
  }

  async function handleChooseRelinkFolder(library: LibrarySummary) {
    if (relinkBusyRef.current) return;
    relinkBusyRef.current = true;
    setRelinkBusy(true);
    setError(null);
    try {
      const path = await chooseRelinkFolder();
      if (path) {
        setRelinkError(null);
        setRelinkRequest({ library, path });
      }
    } catch (reason) {
      setError(messageFrom(reason));
    } finally {
      relinkBusyRef.current = false;
      setRelinkBusy(false);
    }
  }

  async function confirmLibraryRelink() {
    if (
      !relinkRequest ||
      relinkBusyRef.current ||
      scanRunning ||
      semanticRunning ||
      analysisActionBusy
    )
      return;
    const { library, path } = relinkRequest;
    relinkBusyRef.current = true;
    setRelinkBusy(true);
    setRelinkError(null);
    setError(null);
    setRelinkProgress(null);
    try {
      const updated = await relinkLibrary(library.id, path, library.sourcePath, (progress) => {
        if (relinkBusyRef.current) setRelinkProgress(progress);
      });
      setLibraries((current) => current.map((item) => (item.id === updated.id ? updated : item)));
      setRelinkRequest(null);
      requestDataRefresh(true);
      // Refresh the full hierarchy, including any nested sources updated by the operation.
      try {
        setLibraries(await fetchLibraries());
      } catch (reason) {
        setError(messageFrom(reason));
      }
    } catch (reason) {
      setRelinkError(userErrorText(reason));
    } finally {
      relinkBusyRef.current = false;
      setRelinkBusy(false);
      setRelinkProgress(null);
    }
  }

  async function changeLibraryParent(library: LibrarySummary, parentLibraryId: number | null) {
    try {
      await setLibraryParent(library.id, parentLibraryId);
      requestDataRefresh(true);
    } catch (reason) {
      setError(messageFrom(reason));
    }
  }

  async function rescanLibrary(library: LibrarySummary) {
    try {
      const result = await requestLibraryRescan(library.id, {
        importWorkerCount: appSettings.importWorkerCount,
      });
      beginScanProgress({
        taskId: result.taskId,
        libraryId: library.id,
        status: "running",
        stage: "preparing",
        discovered: 0,
        processed: 0,
        succeeded: 0,
        failed: 0,
        skipped: 0,
        missing: 0,
        currentPath: library.sourcePath,
        error: null,
      });
    } catch (reason) {
      setError(messageFrom(reason));
    }
  }

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.isComposing) return;

      const batchEditorVisible =
        batchEditorOpen && (batchEditorAssetIds ?? scopedSelectedIds).length > 0;
      const blockingOverlayOpen =
        savedFiltersOpen ||
        ratingConfirmation !== null ||
        assetContextMenu !== null ||
        settingsOpen ||
        filterPopoverOpen ||
        collectionDialogRequest !== null ||
        relinkRequest !== null ||
        reanalyzeLibraryRequest !== null ||
        pendingImportPath !== null ||
        batchEditorVisible;
      const interactiveTarget = isInteractiveKeyboardTarget(event.target);
      const galleryTarget = isGalleryKeyboardTarget(event.target);

      if (event.key === "Escape") {
        if (savedFiltersOpen) {
          event.preventDefault();
          setSavedFiltersOpen(false);
          return;
        }
        if (ratingConfirmation) {
          event.preventDefault();
          setRatingConfirmation(null);
          return;
        }
        if (assetContextMenu) {
          event.preventDefault();
          closeAssetContextMenu(true);
          return;
        }
        if (settingsOpen) {
          event.preventDefault();
          closeSettingsDialog();
          return;
        }
        if (reanalyzeLibraryRequest !== null) {
          event.preventDefault();
          setReanalyzeLibraryRequest(null);
          return;
        }
        if (relinkRequest !== null) {
          event.preventDefault();
          closeRelinkDialog();
          return;
        }
        if (pendingImportPath !== null) {
          event.preventDefault();
          setPendingImportPath(null);
          return;
        }
        if (collectionDialogRequest !== null) {
          event.preventDefault();
          if (!collectionOperationBusy) setCollectionDialogRequest(null);
          return;
        }
        if (batchEditorVisible) {
          event.preventDefault();
          setBatchEditorOpen(false);
          setBatchEditorAssetIds(null);
          return;
        }
        if (filterPopoverOpen) {
          event.preventDefault();
          setFilterPopoverOpen(false);
          return;
        }
        if (workflowTool !== null) {
          event.preventDefault();
          closeWorkflowTool(true);
          return;
        }
        if (isInteractiveKeyboardTarget(event.target) && !isGalleryKeyboardTarget(event.target)) {
          return;
        }
        event.preventDefault();
        if (viewMode === "single") changeView("grid");
        else clearSelection();
        return;
      }

      if (!blockingOverlayOpen && (event.ctrlKey || event.metaKey) && event.key === ",") {
        event.preventDefault();
        setSettingsOpen(true);
        setFilterPopoverOpen(false);
        return;
      }

      if (event.repeat) {
        if (event.key === " " && galleryTarget) event.preventDefault();
        return;
      }

      if (event.key === " ") {
        const target = event.target instanceof Element ? event.target : null;
        const galleryRoot =
          workspaceMode !== "library"
            ? null
            : viewMode === "single"
              ? target?.closest(".single-workspace")
              : target?.closest(".grid-workspace-results");
        const bodyFocusInLibrary =
          workspaceMode === "library" && target === document.body && activeAsset !== null;

        if (
          blockingOverlayOpen ||
          workflowTool !== null ||
          (interactiveTarget && !galleryTarget) ||
          event.ctrlKey ||
          event.metaKey ||
          event.altKey ||
          event.shiftKey ||
          (!galleryRoot && !bodyFocusInLibrary)
        ) {
          return;
        }
        if (event.repeat) {
          event.preventDefault();
          return;
        }

        const focusedAssetElement = target?.closest<HTMLElement>(
          ".asset-card-shell[data-asset-id], .filmstrip button[data-asset-id]",
        );
        const focusedAssetId = Number(focusedAssetElement?.dataset.assetId);
        const focusedResultIndex = Number(
          focusedAssetElement?.dataset.resultIndex ??
            focusedAssetElement?.closest<HTMLElement>("[data-result-index]")?.dataset.resultIndex,
        );
        const singlePreviewTarget = viewMode === "single" && !Number.isFinite(focusedAssetId);
        const targetAssetId = Number.isFinite(focusedAssetId) ? focusedAssetId : activeAsset?.id;
        if (targetAssetId === undefined) return;

        event.preventDefault();
        toggleAssetSelectionOnlyById(targetAssetId, {
          resultIndex: singlePreviewTarget
            ? (activeAssetIndexRef.current ?? undefined)
            : Number.isInteger(focusedResultIndex)
              ? focusedResultIndex
              : undefined,
        });
        return;
      }

      const target = event.target;
      const gallerySurface =
        target === document.body ||
        target instanceof Window ||
        (target instanceof Element &&
          !!target.closest(".single-workspace, .grid-workspace-results"));
      if (
        blockingOverlayOpen ||
        workflowTool !== null ||
        workspaceMode !== "library" ||
        (interactiveTarget && !galleryTarget) ||
        (!galleryTarget && !gallerySurface)
      )
        return;

      const hasShortcutModifier = event.ctrlKey || event.metaKey || event.altKey || event.shiftKey;
      if (hasShortcutModifier) return;

      const markedAssetIds =
        selectedAssetIds.length > 0 ? scopedSelectedIds : activeAsset ? [activeAsset.id] : [];
      const ratingShortcut = Object.entries(appSettings.shortcuts.ratings).find(([, shortcut]) =>
        shortcutMatches(event.key, shortcut),
      );
      const ratingKey = ratingShortcut ? Number(ratingShortcut[0]) : null;
      const colorShortcut = Object.entries(appSettings.shortcuts.colors).find(([, shortcut]) =>
        shortcutMatches(event.key, shortcut),
      );
      if (!hasShortcutModifier && markedAssetIds.length > 0 && ratingKey !== null) {
        event.preventDefault();
        // Pressing the same rating key again clears the stars, matching what
        // the card, detail panel and workflow rating buttons already do.
        void toggleAssetRatingForSelection(markedAssetIds[0], ratingKey);
        return;
      }
      if (
        !hasShortcutModifier &&
        markedAssetIds.length > 0 &&
        (shortcutMatches(event.key, appSettings.shortcuts.ratingDown) ||
          shortcutMatches(event.key, appSettings.shortcuts.ratingUp))
      ) {
        event.preventDefault();
        const delta = shortcutMatches(event.key, appSettings.shortcuts.ratingUp) ? 1 : -1;
        if (selectedAssetIds.length) {
          setRatingConfirmation({
            ids: [...markedAssetIds],
            delta,
            includesHidden: selectionVisibility.includeHidden,
          });
          return;
        }
        void Promise.all(
          markedAssetIds.map((assetId) => {
            const current = resolveAssetMark(assetId).rating;
            return editAssetRating(assetId, Math.max(0, Math.min(5, current + delta)), true);
          }),
        );
        return;
      }
      if (!hasShortcutModifier && markedAssetIds.length > 0 && colorShortcut) {
        event.preventDefault();
        const colorLabel = colorShortcut[0] as ManualColorLabel;
        void toggleAssetColorLabelForSelection(markedAssetIds[0], colorLabel);
        return;
      }
      const viewShortcut = Object.entries(appSettings.shortcuts.view).find(([, shortcut]) =>
        shortcutMatches(event.key, shortcut),
      );
      if (viewShortcut && !hasShortcutModifier) {
        event.preventDefault();
        if (viewShortcut[0] === "grid") changeView("grid");
        else changeView("single");
        return;
      }
      if (
        interactiveTarget &&
        !galleryTarget &&
        event.key !== "ArrowLeft" &&
        event.key !== "ArrowRight"
      ) {
        return;
      }
      if (event.key === "ArrowLeft" && viewMode === "single") {
        event.preventDefault();
        if (galleryTarget)
          document.querySelector<HTMLElement>(".single-workspace")?.focus({ preventScroll: true });
        navigatePreview(-1);
      } else if (event.key === "ArrowRight" && viewMode === "single") {
        event.preventDefault();
        if (galleryTarget)
          document.querySelector<HTMLElement>(".single-workspace")?.focus({ preventScroll: true });
        navigatePreview(1);
      } else if (event.key === "Enter" && activeAsset && viewMode === "grid") {
        event.preventDefault();
        openSinglePreview(activeAsset, activeAssetIndexRef.current ?? undefined);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    activeAsset,
    assetContextMenu,
    appSettings,
    assets,
    batchEditorOpen,
    batchEditorAssetIds,
    changeView,
    clearSelection,
    closeSettingsDialog,
    closeAssetContextMenu,
    closeWorkflowTool,
    collectionDialogRequest,
    collectionOperationBusy,
    editAssetColorLabel,
    editAssetRating,
    filterPopoverOpen,
    navigatePreview,
    openSinglePreview,
    pendingImportPath,
    reanalyzeLibraryRequest,
    relinkRequest,
    ratingConfirmation,
    closeRelinkDialog,
    resolveAssetMark,
    selectedAssetIds,
    scopedSelectedIds,
    settingsOpen,
    toggleAssetColorLabelForSelection,
    toggleAssetRatingForSelection,
    savedFiltersOpen,
    toggleAssetSelectionOnlyById,
    viewMode,
    workspaceMode,
    workflowTool,
  ]);

  const batchEditorTargetIds = batchEditorAssetIds ?? scopedSelectedIds;
  const showBatchEditor = batchEditorOpen && batchEditorTargetIds.length > 0;
  const workflowScope = workflowAssetScope
    ? {
        kind: "selection" as const,
        query: assetQuery,
        assetIds: workflowAssetScope.assetIds,
      }
    : currentScope;
  const workflowScopeDescription = workflowAssetScope
    ? describeAssetScopeV1(workflowScope, assetTotal)
    : currentScopeDescription;
  const navigationView = workspaceMode === "organization" ? "organization" : "library";

  const gridActionsRef = useRef({
    onStartAssetDrag: beginAssetPointerDrag,
    onSelect: selectAsset,
    onToggleSelection: toggleAssetSelection,
    onOpen: openSinglePreview,
    onClearSelection: clearSelection,
    onUpdateRating: editAssetRatingForSelection,
    onUpdateColorLabel: editAssetColorLabelForSelection,
    onToggleFavorite: toggleFavorite,
  });
  gridActionsRef.current = {
    onStartAssetDrag: beginAssetPointerDrag,
    onSelect: selectAsset,
    onToggleSelection: toggleAssetSelection,
    onOpen: openSinglePreview,
    onClearSelection: clearSelection,
    onUpdateRating: editAssetRatingForSelection,
    onUpdateColorLabel: editAssetColorLabelForSelection,
    onToggleFavorite: toggleFavorite,
  };
  const gridActions = useMemo(
    () => ({
      onStartAssetDrag: (asset: AssetListItem, event: React.PointerEvent<HTMLButtonElement>) =>
        gridActionsRef.current.onStartAssetDrag(asset, event),
      onSelect: (asset: AssetListItem, modifiers?: SelectionModifiers) =>
        gridActionsRef.current.onSelect(asset, modifiers),
      onToggleSelection: (asset: AssetListItem, modifiers?: SelectionModifiers) =>
        gridActionsRef.current.onToggleSelection(asset, modifiers),
      onOpen: (asset: AssetListItem, resultIndex?: number) =>
        gridActionsRef.current.onOpen(asset, resultIndex),
      onClearSelection: () => gridActionsRef.current.onClearSelection(),
      onUpdateRating: (assetId: number, rating: number) =>
        void gridActionsRef.current.onUpdateRating(assetId, rating),
      onUpdateColorLabel: (assetId: number, colorLabel: ManualColorLabel | null) =>
        void gridActionsRef.current.onUpdateColorLabel(assetId, colorLabel),
      onToggleFavorite: (assetId: number) => void gridActionsRef.current.onToggleFavorite(assetId),
    }),
    [],
  );

  function openSettingsDialog() {
    setSettingsOpen(true);
    setFilterPopoverOpen(false);
  }

  return (
    <div
      className={`photo-app${showBatchEditor ? " has-batch-classification" : ""}${
        themeMode === "light" ? " theme-light" : ""
      }`}
      onPointerDownCapture={() => {
        sessionInteractedRef.current = true;
        if (sessionReady && catalogId) sessionWriteAllowedRef.current = true;
      }}
      onKeyDownCapture={() => {
        sessionInteractedRef.current = true;
        if (sessionReady && catalogId) sessionWriteAllowedRef.current = true;
      }}
      onContextMenu={(event) => {
        if (
          event.target instanceof Element &&
          event.target.closest("input, textarea, [contenteditable='true']")
        ) {
          return;
        }
        event.preventDefault();
      }}
    >
      <header className="topbar topbar-with-gallery-toolbar">
        <div className="app-identity">
          <span className="brand-mark">
            <LibraryIcon width="17" height="17" />
          </span>
          <div>
            <strong title={selectedLibrary?.sourcePath ?? browseRootLabel}>{libraryName}</strong>
            <small>PhotoOrganizer</small>
          </div>
        </div>
        <div className="library-stat">
          <strong>{assetTotal.toLocaleString()}</strong>
          <span>张图片</span>
          <i />
          <span>
            {scanRunning
              ? "正在扫描"
              : selectedLibrary
                ? `最近扫描 ${formatDate(selectedLibrary.lastScanAt)}`
                : activeCollection
                  ? "当前收藏夹"
                  : "尚未建立图库"}
          </span>
          <BackgroundTaskStatus
            key={scanProgress?.taskId ?? semanticProgress?.jobId ?? "background-tasks"}
            scanProgress={scanProgress}
            semanticProgress={semanticProgress}
            scanRunning={scanRunning}
            semanticRunning={semanticRunning}
            scanTaskName={scanTaskName}
            semanticTaskName={semanticTaskName}
            cancellingScan={cancellingScan}
            semanticControlBusy={semanticControlBusy}
            onCancelScan={() => void cancelScan()}
            onDismissScan={dismissScanProgress}
            onPauseResumeSemantic={() => void pauseOrResumeSemantic()}
            onCancelSemantic={() => void cancelSemantic()}
          />
        </div>
        {workspaceMode === "organization" && browseRootActive ? null : (
          <div className="topbar-actions">
            <div className="topbar-browse-controls" role="group" aria-label="浏览控制">
              <label className="search-control topbar-search-control" data-toolbar-section="search">
                <SearchIcon width="15" height="15" aria-hidden="true" />
                <input
                  aria-label="搜索图片"
                  placeholder="搜索文件名或路径"
                  value={filter.search ?? ""}
                  onChange={(event) =>
                    updateFilter({ ...filter, search: event.target.value || null })
                  }
                />
              </label>
              <div
                className="sort-controls topbar-sort-controls"
                data-toolbar-section="sort"
                role="group"
                aria-label="排序选项"
              >
                <label
                  className={isColorSortField(sort) ? "sort-select is-color-sort" : "sort-select"}
                >
                  <SortIcon width="15" height="15" aria-hidden="true" />
                  <span className="sr-only">排序</span>
                  <select
                    aria-label="排序"
                    value={sort}
                    onChange={(event) => setSort(event.target.value as SortField)}
                  >
                    {Object.entries(sortLabels).map(([value, label]) => (
                      <option key={value} value={value}>
                        {label}
                      </option>
                    ))}
                  </select>
                </label>
                {isColorSortField(sort) ? (
                  <label className="sort-color-select" title="选择用于排序的颜色">
                    <span>颜色</span>
                    <select
                      aria-label="排序颜色"
                      value={sortColor ?? "red"}
                      onChange={(event) => setSortColor(event.target.value as SortColor)}
                    >
                      {SORT_COLOR_CATEGORIES.map((color) => (
                        <option key={color} value={color}>
                          {sortColorLabels[color]}
                        </option>
                      ))}
                    </select>
                  </label>
                ) : null}
                <button
                  className="direction-control"
                  type="button"
                  onClick={() => setDirection((value) => (value === "asc" ? "desc" : "asc"))}
                  aria-label="切换排序方向"
                  title={direction === "asc" ? "当前升序" : "当前降序"}
                >
                  {direction === "asc" ? "↑" : "↓"}
                </button>
              </div>
              <div
                className="segmented topbar-view-controls"
                data-toolbar-section="view"
                role="group"
                aria-label="视图模式"
              >
                <button
                  type="button"
                  className={viewMode === "grid" ? "is-active" : ""}
                  onClick={() => changeView("grid")}
                  aria-label="网格视图"
                  aria-pressed={viewMode === "grid"}
                  aria-keyshortcuts={appSettings.shortcuts.view.grid}
                  title={`网格视图（${appSettings.shortcuts.view.grid.toUpperCase()}）`}
                >
                  <GridIcon width="15" height="15" aria-hidden="true" />
                </button>
                <button
                  type="button"
                  className={viewMode === "single" ? "is-active" : ""}
                  onClick={() => changeView("single")}
                  aria-label="单图预览"
                  aria-pressed={viewMode === "single"}
                  aria-keyshortcuts={appSettings.shortcuts.view.single}
                  title={`单图预览（${appSettings.shortcuts.view.single.toUpperCase()}）`}
                >
                  <SingleImageIcon width="15" height="15" aria-hidden="true" />
                </button>
              </div>
              <div
                className="filter-popover-anchor topbar-filter-control"
                data-toolbar-section="filter"
                ref={filterPopoverRef}
              >
                <button
                  className={activeFilterCount ? "tool-button is-active" : "tool-button"}
                  type="button"
                  aria-label={activeFilterCount ? `筛选 ${activeFilterCount}` : "筛选"}
                  aria-expanded={filterPopoverOpen}
                  aria-haspopup="dialog"
                  aria-controls="filter-conditions-popover"
                  onClick={() => setFilterPopoverOpen((value) => !value)}
                >
                  <FilterIcon width="15" height="15" aria-hidden="true" />
                  <span className="topbar-filter-label">筛选</span>
                  {activeFilterCount ? <span>{activeFilterCount}</span> : null}
                </button>
                {filterPopoverOpen ? (
                  <FilterConditionsPopover
                    conditions={activeFilterConditions}
                    onClear={() => updateFilter(emptyAssetFilter)}
                    onRemove={(condition) => updateFilter(condition.remove(filter))}
                  />
                ) : null}
              </div>
            </div>
            <div
              className="topbar-action-controls topbar-analysis-controls"
              data-toolbar-section="analysis"
              role="group"
              aria-label="图库操作"
            >
              {semanticModelNotice || subjectModelNotice ? (
                <span
                  className="topbar-model-status"
                  role="status"
                  aria-live={modelCanRetry ? "assertive" : "polite"}
                  title={[semanticModelNotice, subjectModelNotice].filter(Boolean).join("；")}
                >
                  {[semanticModelNotice, subjectModelNotice].filter(Boolean).join("；")}
                </span>
              ) : null}
              {modelCanRetry ? (
                <button
                  className="tool-button topbar-model-control topbar-model-retry-action"
                  type="button"
                  aria-label="重试模型准备"
                  onClick={() => void retryModelPreparation()}
                  disabled={analysisActionBusy || modelPreparationLoading}
                >
                  <span className="topbar-retry-label-full">重试模型准备</span>
                  <span className="topbar-retry-label-compact">重试</span>
                </button>
              ) : null}
              <button
                className="primary-action topbar-analysis-action topbar-model-control"
                type="button"
                aria-label="分析"
                onClick={() => void prepareOrAnalyze()}
                disabled={
                  !selectedLibrary ||
                  semanticRunning ||
                  analysisActionBusy ||
                  modelPreparationLoading
                }
              >
                <PlayIcon width="15" height="15" aria-hidden="true" />
                <span className="topbar-analysis-label">分析</span>
              </button>
            </div>
          </div>
        )}
      </header>

      {showBatchEditor ? (
        <div className="batch-classification-bar">
          <strong>批量修正 {batchEditorTargetIds.length} 张图片</strong>
          <select
            value={batchField}
            onChange={(event) => {
              setBatchField(event.target.value);
              setBatchValue([]);
            }}
          >
            <option value="primary_category">拍摄题材</option>
            <option value="tone">影调</option>
            <option value="dominant_color_category">主色</option>
            <option value="saturation_level">饱和度级别</option>
          </select>
          {batchField === "primary_category" ? (
            <select
              value={batchValue[0] ?? ""}
              onChange={(event) => setBatchValue(event.target.value ? [event.target.value] : [])}
            >
              <option value="">请选择拍摄题材</option>
              {primaryCategoryOptions(semanticCatalog).map((option) => (
                <option value={option.value} key={option.value}>
                  {option.label}
                </option>
              ))}
            </select>
          ) : null}
          {batchField === "tone" ? (
            <select
              value={batchValue[0] ?? ""}
              onChange={(event) => setBatchValue(event.target.value ? [event.target.value] : [])}
            >
              <option value="">请选择影调</option>
              {TONE_OPTIONS.map(([value, label]) => (
                <option value={value} key={value}>
                  {label}
                </option>
              ))}
            </select>
          ) : null}
          {batchField === "dominant_color_category" ? (
            <ColorSwatches value={batchValue} onChange={setBatchValue} ariaLabel="选择主色" />
          ) : null}
          {batchField === "saturation_level" ? (
            <select
              value={batchValue[0] ?? ""}
              onChange={(event) => setBatchValue(event.target.value ? [event.target.value] : [])}
            >
              <option value="">请选择饱和度</option>
              {SATURATION_OPTIONS.map(([value, label]) => (
                <option value={value} key={value}>
                  {label}
                </option>
              ))}
            </select>
          ) : null}
          <button
            className="primary-action"
            type="button"
            onClick={() => void applyBatchClassification()}
          >
            保存
          </button>
          <button
            className="tool-button"
            type="button"
            onClick={() => {
              setBatchEditorOpen(false);
              setBatchEditorAssetIds(null);
            }}
          >
            取消
          </button>
        </div>
      ) : null}

      <div
        className="workspace-shell"
        style={
          {
            "--left-panel-width": `${leftPanelWidth}px`,
            "--right-panel-width": `${rightPanelWidth}px`,
          } as CSSProperties
        }
      >
        <AppNavigationRail
          activeView={navigationView}
          settingsActive={settingsOpen}
          themeMode={themeMode}
          hasBrowseScope={browseRootActive}
          onOpenLibrary={() => {
            setWorkspaceMode("library");
            setWorkflowTool(null);
          }}
          onOpenOrganization={() => {
            setWorkspaceMode("organization");
            setWorkflowTool(null);
          }}
          onOpenSettings={openSettingsDialog}
          onToggleTheme={() => setThemeMode((current) => (current === "dark" ? "light" : "dark"))}
        />
        {workspaceMode === "organization" && browseRootActive ? (
          <main className="center-workspace organization-mode-shell">
            <CopyExportWorkspace
              query={fullAssetQuery}
              selectedAssetIds={scopedSelectedIds}
              hasSelection={selectedAssetIds.length > 0}
              selectionReady={selectionVisibility.ready}
              matchedCount={assetTotal}
              onClose={() => setWorkspaceMode("library")}
            />
          </main>
        ) : (
          <>
            <Sidebar
              libraries={libraries}
              browseNodes={browseNodes}
              selectedLibraryId={currentLibraryId}
              groups={semanticGroups}
              catalog={semanticCatalog}
              filter={filter}
              query={assetQuery}
              refreshKey={refreshKey}
              collections={collections}
              favoriteSourceActive={filter.favoriteOnly}
              allSourceActive={allSourceActive}
              activeCollectionId={filter.collectionId}
              browseRootActive={browseRootActive}
              libraryPanelRatio={sidebarLibraryRatio}
              onLibraryPanelRatioChange={setSidebarLibraryRatio}
              assetDropTargetLibraryId={assetDropTargetLibraryId}
              onImportLibrary={() => void importFolder()}
              onCreateCollection={(name, parentCollectionId) =>
                void createSidebarCollection(name, parentCollectionId)
              }
              onSelectLibrary={selectLibrary}
              onRescanLibrary={(library) => void rescanLibrary(library)}
              onRelinkLibrary={(library) => void handleChooseRelinkFolder(library)}
              isRelinkDisabled={relinkBusy || scanRunning || semanticRunning || analysisActionBusy}
              onReanalyzeLibrary={setReanalyzeLibraryRequest}
              isReanalysisDisabled={isReanalysisDisabled}
              onOpenLibrary={(library) =>
                void openLibraryInExplorer(library.id).catch((reason) =>
                  setError(messageFrom(reason)),
                )
              }
              onShowLibraryInfo={(library) =>
                window.alert(
                  `${library.name}\n${library.sourcePath}\n\n图片：${library.presentCount}\n缺失：${library.missingCount}`,
                )
              }
              onRemoveLibrary={(library) => void removeLibraryById(library)}
              onChangeLibraryParent={(library, parentLibraryId) =>
                void changeLibraryParent(library, parentLibraryId)
              }
              onFilterChange={updateFilter}
              onSelectFavorites={selectFavoriteSource}
              onSelectAll={selectAllSource}
              onSelectCollection={selectCollectionSource}
              onRenameCollection={(collection) =>
                setCollectionDialogRequest({ kind: "rename", collection })
              }
              onMoveCollection={(collection) =>
                setCollectionDialogRequest({ kind: "move-collection", collection })
              }
              onDeleteCollection={(collection, hasChildren) =>
                setCollectionDialogRequest({ kind: "delete", collection, hasChildren })
              }
            />

            <PanelResizeHandle
              side="left"
              value={leftPanelWidth}
              min={LEFT_PANEL_MIN_WIDTH}
              max={LEFT_PANEL_MAX_WIDTH}
              onChange={setLeftPanelWidth}
            />

            <div className="center-column">
              <main
                className={`center-workspace${viewMode === "single" ? " is-single-preview" : ""}`}
                onClick={(event) => {
                  if (event.target === event.currentTarget) clearSelection();
                }}
              >
                {error ? (
                  <div className="global-error" role="alert">
                    <span>{error}</span>
                    <button type="button" onClick={() => setError(null)}>
                      关闭
                    </button>
                  </div>
                ) : null}
                {browseRootActive ? (
                  <>
                    {selectedAssetIds.length > 0 ? (
                      <div className="selection-scope-bar">
                        <div
                          className="topbar-selection-actions"
                          role="group"
                          aria-label="选择操作"
                        >
                          <button className="tool-button" type="button" onClick={clearSelection}>
                            清除选择
                          </button>
                          <button
                            className={batchEditorOpen ? "tool-button is-active" : "tool-button"}
                            type="button"
                            disabled={!scopedSelectedIds.length}
                            onClick={() => {
                              setBatchEditorAssetIds(null);
                              setBatchEditorOpen((value) => !value);
                            }}
                          >
                            批量修正
                          </button>
                          <button
                            className="tool-button"
                            type="button"
                            disabled={!scopedSelectedIds.length}
                            onClick={() =>
                              setCollectionDialogRequest({
                                kind: "add-assets",
                                assetIds: [...scopedSelectedIds],
                              })
                            }
                          >
                            加入收藏
                          </button>
                          {canMoveFromCurrentCollection && activeCollection ? (
                            <button
                              className="tool-button"
                              type="button"
                              disabled={!scopedSelectedIds.length}
                              onClick={() =>
                                setCollectionDialogRequest({
                                  kind: "move-assets",
                                  sourceCollectionId: activeCollection.id,
                                  assetIds: [...scopedSelectedIds],
                                })
                              }
                            >
                              移动到收藏夹
                            </button>
                          ) : null}
                          {canRemoveFromCurrentCollection ? (
                            <button
                              className="tool-button"
                              type="button"
                              disabled={collectionOperationBusy || !scopedSelectedIds.length}
                              onClick={() =>
                                void removeSelectionFromCurrentCollection(scopedSelectedIds)
                              }
                            >
                              移出收藏
                            </button>
                          ) : null}
                          <button
                            className="tool-button"
                            type="button"
                            disabled={scopedSelectedIds.length < 2}
                            onClick={() => openWorkflowTool("compare")}
                          >
                            比较
                          </button>
                          <button
                            className="tool-button"
                            type="button"
                            disabled={!scopedSelectedIds.length}
                            onClick={() => openWorkflowTool("duplicates")}
                          >
                            重复审阅
                          </button>
                          {scopedSelectedIds.length === 1 ? (
                            <button
                              className="tool-button"
                              type="button"
                              onClick={() => openWorkflowTool("edit")}
                            >
                              编辑副本
                            </button>
                          ) : null}
                        </div>

                        <span className="selection-count" role="status">
                          已选择 {selectedAssetIds.length} 张
                        </span>
                        {selectionVisibility.ready ? (
                          selectionVisibility.hiddenCount > 0 ? (
                            <span>
                              当前可见 {selectionVisibility.visibleIds.length} 张 · 隐藏{" "}
                              {selectionVisibility.hiddenCount} 张
                            </span>
                          ) : null
                        ) : selectionVisibility.error ? (
                          "无法确认选择范围"
                        ) : (
                          "正在确认选择范围"
                        )}
                        {selectionVisibility.error ? (
                          <button
                            type="button"
                            className="tool-button"
                            onClick={selectionVisibility.retry}
                          >
                            重试
                          </button>
                        ) : null}
                        {selectionVisibility.hiddenCount > 0 ? (
                          <label>
                            <input
                              type="checkbox"
                              checked={selectionVisibility.includeHidden}
                              onChange={(event) =>
                                selectionVisibility.setIncludeHidden(event.target.checked)
                              }
                            />
                            包含隐藏项
                          </label>
                        ) : null}
                      </div>
                    ) : null}
                    <div className="content-toolbar">
                      <div className="content-toolbar-summary">
                        <strong>
                          全部匹配 {currentAssetPageReady ? assetTotal.toLocaleString() : "—"} 张
                        </strong>
                        <span>
                          {activeFilterCount
                            ? browseRootLabel + " · " + activeFilterCount + " 项筛选"
                            : browseRootLabel}
                        </span>
                        {locateNotice ? (
                          <em className="locate-notice" role="status">
                            {locateNotice}
                          </em>
                        ) : null}
                      </div>
                      <div className="content-toolbar-manual">
                        <ManualMarkFilterBar filter={filter} onFilterChange={updateFilter} />
                      </div>
                      <div className="content-toolbar-controls">
                        <button type="button" className="tool-button content-toolbar-query"
                          onClick={() => setSavedFiltersOpen(true)}>动态筛选</button>
                        <button
                          type="button"
                          className="tool-button content-toolbar-query"
                          disabled={!activeAsset || loading || searchPending}
                          title={
                            activeAsset
                              ? `定位 ${activeAsset.fileName} 在其所属图库中的位置`
                              : "先在画面中选中一张照片，再定位它在图库中的位置"
                          }
                          onClick={locateActiveAssetInLibrary}
                        >
                          <FolderIcon width="15" height="15" />
                          <span>定位图库</span>
                        </button>
                        <button
                          type="button"
                          className="tool-button content-toolbar-query"
                          disabled={
                            selectingAllMatches ||
                            loading ||
                            searchPending ||
                            !currentAssetPageReady ||
                            currentAssetTotal === 0
                          }
                          aria-busy={selectingAllMatches}
                          title="选择当前完整筛选结果，包括尚未加载的图片"
                          onClick={() => void selectAllMatchingAssets()}
                        >
                          {selectingAllMatches ? "正在选择…" : "选择全部匹配"}
                        </button>
                        <button
                          ref={aiSearchTriggerRef}
                          type="button"
                          className={
                            workflowTool === "search"
                              ? "tool-button content-toolbar-query is-active"
                              : "tool-button content-toolbar-query"
                          }
                          aria-label="AI 搜索"
                          aria-expanded={workflowTool === "search"}
                          title="AI 搜索"
                          onClick={() => openWorkflowTool("search")}
                        >
                          <SearchIcon width="15" height="15" />
                          <span>AI 搜索</span>
                        </button>
                        {activeAsset ? (
                          <button
                            type="button"
                            className={
                              workflowTool === "similar"
                                ? "tool-button content-toolbar-query is-active"
                                : "tool-button content-toolbar-query"
                            }
                            aria-expanded={workflowTool === "similar"}
                            title={"查找与 " + activeAsset.fileName + " 相似的图片"}
                            onClick={() => openWorkflowTool("similar")}
                          >
                            找相似
                          </button>
                        ) : null}
                        <label className="group-select-control">
                          <span>分组</span>
                          <select
                            aria-label="分组"
                            value={groupBy}
                            onChange={(event) => setGroupBy(event.target.value as AssetGroupBy)}
                          >
                            {GROUP_BY_OPTIONS.map((option) => (
                              <option value={option.value} key={option.value}>
                                {option.label}
                              </option>
                            ))}
                          </select>
                        </label>
                        <AnalysisStatusFilterBar
                          filter={filter}
                          visible={(selectedLibrary?.semanticPendingCount ?? 0) > 0}
                          onFilterChange={updateFilter}
                        />
                        {viewMode === "single" && activeAsset ? (
                          <button
                            type="button"
                            className={`single-selection-toggle single-selection-toolbar-toggle${
                              selectedAssetIds.includes(activeAsset.id) ? " is-selected" : ""
                            }`}
                            onClick={() => toggleAssetSelection(activeAsset)}
                            aria-label={
                              selectedAssetIds.includes(activeAsset.id)
                                ? `取消选择 ${activeAsset.fileName}`
                                : `选择 ${activeAsset.fileName}`
                            }
                            aria-pressed={selectedAssetIds.includes(activeAsset.id)}
                            aria-keyshortcuts="Space"
                            title={
                              selectedAssetIds.includes(activeAsset.id)
                                ? "取消选择（空格）"
                                : "选择（空格）"
                            }
                          >
                            <span className="single-selection-mark" aria-hidden="true">
                              {selectedAssetIds.includes(activeAsset.id) ? (
                                <CheckIcon width="14" height="14" />
                              ) : null}
                            </span>
                          </button>
                        ) : null}
                      </div>
                    </div>
                    {!currentAssetPageReady ? (
                      <GridLoading />
                    ) : (
                      <>
                        {viewMode === "single" ? (
                          <SinglePreview
                            entries={previewStripEntriesWithMarks}
                            selected={activeAsset}
                            controller={previewController}
                            selectedAssetIds={selectedAssetIds}
                            windowKey={JSON.stringify([previewStripScopeKey, groupBy])}
                            onAssetContextMenu={openAssetContextMenu}
                            onSelect={selectPreview}
                            onToggleSelection={toggleAssetSelectionOnly}
                            onRequestWindow={requestPreviewStripWindow}
                            onRequestWindowAt={requestPreviewStripWindowAt}
                            onScrubNavigate={requestScrubNavigate}
                            hintLabelByAssetId={previewStripHintLabels}
                            onViewportMetricsChange={updatePreviewStripViewport}
                            viewportWidth={previewStripViewport.width}
                            viewportPitch={previewStripViewport.pitch}
                            trackTotal={groupBy === "none" && assetTotal > 0 ? assetTotal : null}
                          />
                        ) : null}
                        <div
                          key={gridViewportKey}
                          className="grid-workspace-shell"
                          hidden={viewMode === "single"}
                          style={{ display: viewMode === "single" ? "none" : undefined }}
                        >
                          <div
                            ref={gridResultsRef}
                            className="grid-workspace-results"
                            tabIndex={-1}
                            onScroll={handleGridResultsScroll}
                            onWheel={handleGridZoomWheel}
                            style={
                              {
                                "--grid-column-count": effectiveGridColumns,
                              } as CSSProperties
                            }
                          >
                            {currentAssetTotal > 0 ? (
                              <GridWorkspace
                                assets={currentAssets.slice(0, PAGE_SIZE)}
                                query={fullAssetQuery}
                                queryV1={{ ...assetQuery, page: 1, pageSize: PAGE_SIZE }}
                                queryKey={fullAssetQueryKey}
                                total={currentAssetTotal}
                                pageSize={PAGE_SIZE}
                                scrollToIndex={virtualGridScrollTargetIndex}
                                onScrollToIndexApplied={() => setVirtualGridScrollTargetIndex(null)}
                                refreshKey={refreshKey}
                                gridColumns={effectiveGridColumns}
                                active={activeAsset}
                                activeAssetId={activeAssetId}
                                selectedAssetIds={selectedAssetIds}
                                assetOverrides={assetOverrides}
                                groupBy={groupBy}
                                semanticCatalog={semanticCatalog}
                                onStartAssetDrag={gridActions.onStartAssetDrag}
                                onSelect={gridActions.onSelect}
                                onToggleSelection={gridActions.onToggleSelection}
                                onOpen={gridActions.onOpen}
                                onAssetContextMenu={openAssetContextMenu}
                                onClearSelection={gridActions.onClearSelection}
                                onUpdateRating={gridActions.onUpdateRating}
                                onUpdateColorLabel={gridActions.onUpdateColorLabel}
                                favoriteAssetIds={favoriteAssetIds}
                                onToggleFavorite={gridActions.onToggleFavorite}
                                onError={setError}
                              />
                            ) : (
                              <section className="library-empty">
                                <SingleImageIcon width="28" height="28" />
                                <h2>没有符合条件的图片</h2>
                                <p>
                                  {activeFilterCount
                                    ? "调整或清除组合筛选后重试。"
                                    : "重新扫描目录，或导入包含 JPEG、PNG、WebP 的文件夹。"}
                                </p>
                              </section>
                            )}
                            {loadingMoreAssets ? (
                              <div className="asset-load-status" role="status">
                                正在加载更多图片…
                              </div>
                            ) : null}
                          </div>
                          <GridScrollHint scrollHostRef={gridResultsRef} />
                        </div>
                      </>
                    )}
                  </>
                ) : catalogStartupError ? (
                  <section className="library-empty" role="alert">
                    <h2>图库暂不可用</h2>
                    <p>{catalogStartupError}</p>
                    <button
                      className="primary-action"
                      type="button"
                      onClick={() => void importFolder()}
                    >
                      <ImportIcon width="16" height="16" />
                      选择照片文件夹
                    </button>
                  </section>
                ) : !catalogReady || loading ? (
                  <section className="library-empty" role="status" aria-live="polite">
                    <h2>正在准备本地图库</h2>
                    <p>正在完成本地数据库初始化并读取图库列表。</p>
                  </section>
                ) : !loading ? (
                  <section className="welcome-state" aria-labelledby="welcome-state-title">
                    <div className="welcome-state-rule" aria-hidden="true" />
                    <div className="welcome-state-copy">
                      <LibraryIcon className="welcome-state-icon" width="20" height="20" />
                      <h1 id="welcome-state-title">建立本地图片库</h1>
                      <div className="welcome-state-actions">
                        <button
                          className="primary-action"
                          type="button"
                          onClick={() => void importFolder()}
                        >
                          <ImportIcon width="16" height="16" />
                          选择照片文件夹
                        </button>
                        <span>JPEG · PNG · WebP</span>
                      </div>
                      <small className="welcome-state-local-note">本地处理 · 不修改原图</small>
                    </div>
                  </section>
                ) : null}
              </main>
              {workflowTool && selectedLibrary ? (
                <>
                  {workflowTool === "search" ? null : (
                    <WorkflowHeightResizeHandle
                      value={workflowPanelHeight}
                      min={WORKFLOW_HEIGHT_MIN}
                      max={WORKFLOW_HEIGHT_MAX}
                      step={WORKFLOW_HEIGHT_STEP}
                      onChange={setWorkflowPanelHeight}
                    />
                  )}
                  <div
                    className={
                      workflowTool === "search"
                        ? "workflow-embedded-shell is-floating-search"
                        : "workflow-embedded-shell"
                    }
                    style={{ "--workflow-height": `${workflowPanelHeight}px` } as CSSProperties}
                  >
                    <WorkflowWorkspace
                      key={workflowTool}
                      embedded
                      floatingSearch={workflowTool === "search"}
                      initialTool={workflowTool}
                      libraryId={selectedLibrary.id}
                      selectedAssetIds={workflowAssetScope?.assetIds ?? scopedSelectedIds}
                      contextWorkflowAssetIds={
                        workflowTool === "duplicates" ? workflowAssetScope?.assetIds : undefined
                      }
                      activeAsset={workflowAssetScope?.asset ?? detailPanelAsset}
                      scope={workflowScope}
                      scopeDescription={workflowScopeDescription}
                      onSelectAsset={selectWorkflowAsset}
                      onToggleSelection={(assetId, modifiers) =>
                        toggleAssetSelectionById(assetId, modifiers)
                      }
                      onUpdateRating={(assetId, rating) =>
                        editAssetRatingForSelection(assetId, rating)
                      }
                      onUpdateColorLabel={(assetId, colorLabel) =>
                        editAssetColorLabelForSelection(assetId, colorLabel)
                      }
                      onOpenAsset={openWorkflowAsset}
                      onBack={() => closeWorkflowTool(true)}
                      onFavoriteChange={(assetId, favorite) => {
                        setFavoriteAssetIds((current) => {
                          const next = new Set(current);
                          if (favorite) next.add(assetId);
                          else next.delete(assetId);
                          return next;
                        });
                        if (filter.favoriteOnly && !favorite) requestDataRefresh(true);
                      }}
                      onCollectionsChange={() => {
                        void Promise.all([fetchCollections(), fetchBrowseNodes()])
                          .then(([nextCollections, nextBrowseNodes]) => {
                            setCollections(nextCollections);
                            setBrowseNodes(nextBrowseNodes);
                            if (filter.excludedCollectionId != null) requestDataRefresh(true);
                          })
                          .catch((reason) => setError(messageFrom(reason)));
                      }}
                    />
                  </div>
                </>
              ) : null}
            </div>

            <PanelResizeHandle
              side="right"
              value={rightPanelWidth}
              min={RIGHT_PANEL_MIN_WIDTH}
              max={RIGHT_PANEL_MAX_WIDTH}
              onChange={setRightPanelWidth}
            />

            <DetailPanel
              asset={detailPanelAsset}
              semanticStatus={semanticStatus}
              subjectStatus={subjectStatus}
              previewNavigator={previewController.navigator}
              onReanalyze={(asset) => void analyzeOne(asset)}
              classificationRegistry={classificationRegistry}
              catalog={semanticCatalog}
              onUpdateClassification={(assetId, field, value) =>
                void editClassification(assetId, field, value)
              }
              onUpdateTagOverride={(assetId, tagId, state) =>
                void editTagOverride(assetId, tagId, state)
              }
              onRestoreAuto={(assetId, field) => void restoreClassification(assetId, field)}
              onUpdateRating={(assetId, rating) =>
                void editAssetRatingForSelection(assetId, rating)
              }
              onUpdateColorLabel={(assetId, colorLabel) =>
                void editAssetColorLabelForSelection(assetId, colorLabel)
              }
            />
          </>
        )}
      </div>
      {assetContextMenu ? (
        <div
          ref={assetContextMenuRef}
          className="library-context-menu asset-context-menu"
          role="menu"
          aria-label="图片操作"
          style={{ left: assetContextMenu.point.x, top: assetContextMenu.point.y }}
          onContextMenu={(event) => {
            event.preventDefault();
            event.stopPropagation();
          }}
        >
          {assetContextMenu.wasSelected ? (
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                closeAssetContextMenu();
                clearSelection();
              }}
            >
              清除选择
            </button>
          ) : null}
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              setBatchEditorAssetIds([...assetContextMenu.assetIds]);
              setBatchEditorOpen(true);
              closeAssetContextMenu();
            }}
          >
            批量修正
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              setCollectionDialogRequest({
                kind: "add-assets",
                assetIds: [...assetContextMenu.assetIds],
              });
              closeAssetContextMenu();
            }}
          >
            加入收藏
          </button>
          {canMoveFromCurrentCollection && activeCollection ? (
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                setCollectionDialogRequest({
                  kind: "move-assets",
                  sourceCollectionId: activeCollection.id,
                  assetIds: [...assetContextMenu.assetIds],
                });
                closeAssetContextMenu();
              }}
            >
              移动到收藏夹
            </button>
          ) : null}
          {canRemoveFromCurrentCollection ? (
            <button
              type="button"
              role="menuitem"
              disabled={collectionOperationBusy}
              onClick={() => {
                const targetIds = [...assetContextMenu.assetIds];
                closeAssetContextMenu();
                void removeSelectionFromCurrentCollection(targetIds);
              }}
            >
              移出收藏
            </button>
          ) : null}
          <button
            type="button"
            role="menuitem"
            disabled={assetContextMenu.assetIds.length < 2}
            onClick={() => {
              const scope = {
                asset: assetContextMenu.asset,
                assetIds: [
                  assetContextMenu.asset.id,
                  ...assetContextMenu.assetIds.filter(
                    (assetId) => assetId !== assetContextMenu.asset.id,
                  ),
                ],
              };
              closeAssetContextMenu();
              openWorkflowTool("compare", scope);
            }}
          >
            比较
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              const scope = {
                asset: assetContextMenu.asset,
                assetIds: [...assetContextMenu.assetIds],
              };
              closeAssetContextMenu();
              openWorkflowTool("duplicates", scope);
            }}
          >
            重复审阅
          </button>
          {assetContextMenu.assetIds.length === 1 ? (
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                const scope = {
                  asset: assetContextMenu.asset,
                  assetIds: [...assetContextMenu.assetIds],
                };
                closeAssetContextMenu();
                openWorkflowTool("edit", scope);
              }}
            >
              编辑副本
            </button>
          ) : null}
        </div>
      ) : null}
      {collectionDialogRequest ? (
        <CollectionActionDialog
          request={collectionDialogRequest}
          collections={collections}
          busy={collectionOperationBusy}
          onClose={() => {
            if (!collectionOperationBusy) setCollectionDialogRequest(null);
          }}
          onSubmit={(submission) => void submitCollectionDialog(submission)}
        />
      ) : null}
      {pendingImportPath ? (
        <ImportLibraryDialog
          path={pendingImportPath}
          includeSubfolders={includeImportSubfolders}
          includeSubfolderImages={includeImportSubfolderImages}
          onIncludeSubfoldersChange={(value) => {
            if (includeImportSubfolderImages) setIncludeImportSubfolders(value);
          }}
          onIncludeSubfolderImagesChange={(value) => {
            setIncludeImportSubfolderImages(value);
            if (!value) setIncludeImportSubfolders(false);
          }}
          onCancel={() => setPendingImportPath(null)}
          onConfirm={() => void confirmImport()}
        />
      ) : null}
      {settingsOpen ? (
        <SettingsDialog
          settings={appSettings}
          onApplyGridColumns={() => setGridColumns(appSettings.defaultGridColumns)}
          gpuCapabilities={gpuCapabilities}
          themeMode={themeMode}
          onChange={updateAppSettings}
          onThemeChange={setThemeMode}
          onReset={() => {
            updateAppSettings(normalizeAppSettings(DEFAULT_APP_SETTINGS));
            setThemeMode("dark");
          }}
          onClose={closeSettingsDialog}
        />
      ) : null}
      {savedFiltersOpen ? (
        <SavedFiltersDialog
          catalogId={catalogId}
          query={assetQuery}
          onClose={() => setSavedFiltersOpen(false)}
          onApply={(saved) => {
            invalidateAssetRequests();
            setSearchPending(false);
            setAssetQuery((current) => applySavedFilter(current, saved));
            setSavedFiltersOpen(false);
          }}
        />
      ) : null}
      {ratingConfirmation ? (
        <div className="modal-backdrop">
          <section
            className="import-library-dialog"
            role="dialog"
            aria-modal="true"
            aria-label="确认批量评分"
          >
            <h2>确认批量评分</h2>
            <p>
              将为
              {ratingConfirmation.includesHidden ? "包含隐藏项的选择范围" : "当前筛选中已选的范围"}
              内的 {ratingConfirmation.ids.length} 张照片
              {"rating" in ratingConfirmation
                ? `设置 ${ratingConfirmation.rating} 星。`
                : `分别${ratingConfirmation.delta === 1 ? "提高" : "降低"}一级评分。`}
            </p>
            <div className="dialog-actions">
              <button
                autoFocus
                className="tool-button"
                type="button"
                onClick={() => setRatingConfirmation(null)}
              >
                取消
              </button>
              <button
                className="primary-action"
                type="button"
                onClick={async () => {
                  const confirmation = ratingConfirmation;
                  setRatingConfirmation(null);
                  try {
                    await applyBatchRating(
                      confirmation.ids,
                      "rating" in confirmation
                        ? { rating: confirmation.rating }
                        : { delta: confirmation.delta },
                    );
                    requestDataRefresh(true);
                  } catch (reason) {
                    setError(messageFrom(reason));
                  }
                }}
              >
                确认评分
              </button>
            </div>
          </section>
        </div>
      ) : null}
      {reanalyzeLibraryRequest ? (
        <ReanalyzeLibraryDialog
          library={reanalyzeLibraryRequest}
          disabled={isReanalysisDisabled(reanalyzeLibraryRequest)}
          onCancel={closeReanalyzeLibraryDialog}
          onConfirm={() => void confirmLibraryReanalysis()}
        />
      ) : null}
      {relinkRequest ? (
        <RelinkLibraryDialog
          library={relinkRequest.library}
          path={relinkRequest.path}
          busy={relinkBusy}
          progress={relinkProgress}
          error={relinkError}
          disabled={scanRunning || semanticRunning || analysisActionBusy}
          onCancel={closeRelinkDialog}
          onConfirm={() => void confirmLibraryRelink()}
        />
      ) : null}
    </div>
  );
}

function RelinkLibraryDialog({
  library,
  path,
  busy,
  progress,
  disabled,
  error,
  onCancel,
  onConfirm,
}: {
  library: LibrarySummary;
  path: string;
  busy: boolean;
  progress: LibraryRelinkProgress | null;
  disabled: boolean;
  error: string | null;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  const dialogRef = useRef<HTMLElement | null>(null);
  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return undefined;
    const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    dialog.querySelector<HTMLElement>("[data-dialog-initial-focus]")?.focus();
    const handleTab = (event: KeyboardEvent) => {
      if (event.key !== "Tab") return;
      const controls = Array.from(
        dialog.querySelectorAll<HTMLButtonElement>("button:not(:disabled)"),
      );
      if (!controls.length) {
        event.preventDefault();
        dialog.focus();
      } else if (
        event.shiftKey &&
        (document.activeElement === controls[0] || document.activeElement === dialog)
      ) {
        event.preventDefault();
        controls[controls.length - 1].focus();
      } else if (!event.shiftKey && document.activeElement === controls[controls.length - 1]) {
        event.preventDefault();
        controls[0].focus();
      }
    };
    dialog.addEventListener("keydown", handleTab);
    return () => {
      dialog.removeEventListener("keydown", handleTab);
      previous?.focus();
    };
  }, []);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;
    if (busy) dialog.focus();
    else if (document.activeElement === dialog) {
      dialog.querySelector<HTMLElement>("[data-dialog-initial-focus]")?.focus();
    }
  }, [busy]);

  return (
    <div className="modal-backdrop" role="presentation">
      <section
        ref={dialogRef}
        className="collection-action-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="relink-library-title"
        tabIndex={-1}
      >
        <div className="dialog-heading">
          <h2 id="relink-library-title">更改图库地址</h2>
          <button
            type="button"
            className="dialog-close"
            onClick={onCancel}
            disabled={busy}
            aria-label="关闭"
          >
            ×
          </button>
        </div>
        <p>图库“{library.name}”</p>
        <div className="relink-paths">
          <div>
            <strong>原地址</strong>
            <p className="dialog-path">{library.sourcePath}</p>
          </div>
          <div>
            <strong>新地址</strong>
            <p className="dialog-path">{path}</p>
          </div>
        </div>
        <p className="reanalyze-library-dialog-copy">
          将校验新目录并更新图库关联，同目录下的嵌套图库地址也会同步更新。图片
          ID、收藏、标记和分析结果会保留，原图不会被移动或修改。
        </p>
        {busy ? (
          <p role="status">
            {progress && progress.total > 0
              ? `正在校验图片 ${progress.verified} / ${progress.total}`
              : "正在校验并更新图库地址，请稍候…"}
          </p>
        ) : null}
        {error ? <p role="alert">{error}</p> : null}
        <div className="dialog-actions">
          <button
            type="button"
            className="tool-button"
            data-dialog-initial-focus
            onClick={onCancel}
            disabled={busy}
          >
            取消
          </button>
          <button
            type="button"
            className="primary-action"
            onClick={onConfirm}
            disabled={busy || disabled}
          >
            确认更改
          </button>
        </div>
      </section>
    </div>
  );
}

function ImportLibraryDialog({
  path,
  includeSubfolders,
  includeSubfolderImages,
  onIncludeSubfoldersChange,
  onIncludeSubfolderImagesChange,
  onCancel,
  onConfirm,
}: {
  path: string;
  includeSubfolders: boolean;
  includeSubfolderImages: boolean;
  onIncludeSubfoldersChange: (value: boolean) => void;
  onIncludeSubfolderImagesChange: (value: boolean) => void;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  return (
    <div className="modal-backdrop" role="presentation">
      <section
        className="import-library-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="import-library-dialog-title"
      >
        <div className="dialog-heading">
          <h2 id="import-library-dialog-title">确认导入方式</h2>
          <button type="button" className="dialog-close" onClick={onCancel} aria-label="关闭">
            ×
          </button>
        </div>
        <p className="dialog-path" title={path}>
          {path}
        </p>
        <label className="import-option">
          <input
            type="checkbox"
            aria-label="导入子文件夹中的图片"
            checked={includeSubfolderImages}
            onChange={(event) => onIncludeSubfolderImagesChange(event.target.checked)}
          />
          <span>
            <strong>导入子文件夹中的图片</strong>
          </span>
        </label>
        <label className={`import-option${includeSubfolderImages ? "" : " is-disabled"}`}>
          <input
            type="checkbox"
            aria-label="按子文件夹建立图库结构"
            checked={includeSubfolders}
            disabled={!includeSubfolderImages}
            onChange={(event) => onIncludeSubfoldersChange(event.target.checked)}
          />
          <span>
            <strong>按子文件夹建立图库结构</strong>
          </span>
        </label>
        <div className="dialog-actions">
          <button type="button" className="tool-button" onClick={onCancel}>
            取消
          </button>
          <button type="button" className="primary-action" onClick={onConfirm}>
            开始导入
          </button>
        </div>
      </section>
    </div>
  );
}

function ReanalyzeLibraryDialog({
  library,
  disabled,
  onCancel,
  onConfirm,
}: {
  library: LibrarySummary;
  disabled: boolean;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  const dialogRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return undefined;
    const previousFocus =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const focusableElements = () =>
      Array.from(
        dialog.querySelectorAll<HTMLElement>(
          'button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])',
        ),
      ).filter((element) => !element.hasAttribute("hidden"));
    const initialFocus =
      dialog.querySelector<HTMLElement>("[data-dialog-initial-focus]:not(:disabled)") ??
      focusableElements()[0];
    const focusFrame = window.requestAnimationFrame(() => initialFocus?.focus());
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        onCancel();
        return;
      }
      if (event.key !== "Tab") return;
      const focusable = focusableElements();
      if (focusable.length === 0) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };
    dialog.addEventListener("keydown", handleKeyDown);
    return () => {
      window.cancelAnimationFrame(focusFrame);
      dialog.removeEventListener("keydown", handleKeyDown);
      previousFocus?.focus();
    };
  }, [onCancel]);

  return (
    <div className="modal-backdrop" role="presentation">
      <section
        ref={dialogRef}
        className="collection-action-dialog reanalyze-library-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="reanalyze-library-dialog-title"
      >
        <div className="dialog-heading">
          <h2 id="reanalyze-library-dialog-title">重新分析图库</h2>
          <button type="button" className="dialog-close" onClick={onCancel} aria-label="关闭">
            ×
          </button>
        </div>
        <p className="reanalyze-library-dialog-copy">
          将重新分析“{library.name}
          ”及其登记的来源子图库。已有自动分析结果只会在新结果成功写入后逐张替换；失败或取消时保留先前有效结果。
        </p>
        <p className="reanalyze-library-dialog-copy">
          手动标签、星级、颜色标记、收藏、图库索引和缩略图会保留。此操作不会重新导入图片，也不会修改原图。
        </p>
        <div className="dialog-actions">
          <button
            type="button"
            className="tool-button"
            data-dialog-initial-focus
            onClick={onCancel}
          >
            取消
          </button>
          <button type="button" className="primary-action" onClick={onConfirm} disabled={disabled}>
            重新分析
          </button>
        </div>
      </section>
    </div>
  );
}

type AppNavigationView = "library" | "organization";

function AppNavigationRail({
  activeView,
  settingsActive,
  themeMode,
  hasBrowseScope,
  onOpenLibrary,
  onOpenOrganization,
  onOpenSettings,
  onToggleTheme,
}: {
  activeView: AppNavigationView;
  settingsActive: boolean;
  themeMode: AppThemeMode;
  hasBrowseScope: boolean;
  onOpenLibrary: () => void;
  onOpenOrganization: () => void;
  onOpenSettings: () => void;
  onToggleTheme: () => void;
}) {
  return (
    <nav className="app-navigation-rail" aria-label="工作区导航">
      <div className="app-navigation-rail-main">
        <button
          className={
            activeView === "library"
              ? "app-navigation-rail-button is-active"
              : "app-navigation-rail-button"
          }
          type="button"
          aria-label="图库"
          aria-pressed={activeView === "library"}
          title="图库"
          onClick={onOpenLibrary}
        >
          <HomeIcon width="20" height="20" />
          <span className="sr-only">图库</span>
        </button>
        <button
          className={
            activeView === "organization"
              ? "app-navigation-rail-button is-active"
              : "app-navigation-rail-button"
          }
          type="button"
          aria-label="整理预览"
          aria-pressed={activeView === "organization"}
          title="整理预览"
          disabled={!hasBrowseScope}
          onClick={onOpenOrganization}
        >
          <BooksIcon width="20" height="20" />
          <span className="sr-only">整理预览</span>
        </button>
      </div>
      <div className="app-navigation-rail-footer">
        <button
          className="app-navigation-rail-button app-navigation-rail-theme-toggle"
          type="button"
          aria-label={themeMode === "dark" ? "切换到白天模式" : "切换到深色模式"}
          title={themeMode === "dark" ? "切换到白天模式" : "切换到深色模式"}
          onClick={onToggleTheme}
        >
          {themeMode === "dark" ? (
            <SunIcon width="20" height="20" />
          ) : (
            <MoonIcon width="20" height="20" />
          )}
          <span className="sr-only">{themeMode === "dark" ? "白天模式" : "深色模式"}</span>
        </button>
        <button
          className={
            settingsActive ? "app-navigation-rail-button is-active" : "app-navigation-rail-button"
          }
          type="button"
          aria-label="打开设置"
          aria-pressed={settingsActive}
          title="设置（Ctrl+,）"
          onClick={onOpenSettings}
        >
          <SettingsIcon width="20" height="20" />
          <span className="sr-only">设置</span>
        </button>
      </div>
    </nav>
  );
}

function WorkflowHeightResizeHandle({
  value,
  min,
  max,
  step,
  onChange,
}: {
  value: number;
  min: number;
  max: number;
  step: number;
  onChange: (value: number) => void;
}) {
  const dragRef = useRef<{ pointerId: number; startY: number; startHeight: number } | null>(null);

  useEffect(() => {
    const handlePointerMove = (event: PointerEvent) => {
      const drag = dragRef.current;
      if (!drag || drag.pointerId !== (event.pointerId || 1)) return;
      event.preventDefault();
      const clientY = Number.isFinite(event.clientY) ? event.clientY : drag.startY;
      const nextHeight = drag.startHeight - (clientY - drag.startY);
      onChange(Math.max(min, Math.min(max, nextHeight)));
    };
    const finishPointerDrag = (event: PointerEvent) => {
      if (dragRef.current?.pointerId === (event.pointerId || 1)) dragRef.current = null;
    };

    document.addEventListener("pointermove", handlePointerMove, { passive: false });
    document.addEventListener("pointerup", finishPointerDrag);
    document.addEventListener("pointercancel", finishPointerDrag);
    return () => {
      document.removeEventListener("pointermove", handlePointerMove);
      document.removeEventListener("pointerup", finishPointerDrag);
      document.removeEventListener("pointercancel", finishPointerDrag);
    };
  }, [max, min, onChange]);

  const changeByKeyboard = (event: React.KeyboardEvent<HTMLDivElement>) => {
    if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
    event.preventDefault();
    const delta = event.key === "ArrowUp" ? step : -step;
    onChange(Math.max(min, Math.min(max, value + delta)));
  };

  return (
    <div
      className="workflow-height-resize-handle"
      role="separator"
      aria-label="调整查找与审阅高度"
      aria-orientation="horizontal"
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={Math.round(value)}
      aria-valuetext={`查找与审阅高度 ${Math.round(value)} 像素`}
      tabIndex={0}
      onKeyDown={changeByKeyboard}
      onPointerDown={(event) => {
        event.preventDefault();
        dragRef.current = {
          pointerId: event.pointerId || 1,
          startY: Number.isFinite(event.clientY) ? event.clientY : 0,
          startHeight: value,
        };
        event.currentTarget.setPointerCapture?.(event.pointerId);
      }}
    />
  );
}

function PanelResizeHandle({
  side,
  value,
  min,
  max,
  onChange,
}: {
  side: "left" | "right";
  value: number;
  min: number;
  max: number;
  onChange: (value: number) => void;
}) {
  const dragRef = useRef<{ pointerId: number; startX: number; startWidth: number } | null>(null);

  useEffect(() => {
    const handlePointerMove = (event: PointerEvent) => {
      const drag = dragRef.current;
      if (!drag || drag.pointerId !== (event.pointerId || 1)) return;
      event.preventDefault();
      const direction = side === "left" ? 1 : -1;
      const clientX = Number.isFinite(event.clientX) ? event.clientX : drag.startX;
      const delta = (clientX - drag.startX) * direction;
      onChange(Math.max(min, Math.min(max, drag.startWidth + delta)));
    };
    const finishPointerDrag = (event: PointerEvent) => {
      if (dragRef.current?.pointerId === (event.pointerId || 1)) dragRef.current = null;
    };

    document.addEventListener("pointermove", handlePointerMove, { passive: false });
    document.addEventListener("pointerup", finishPointerDrag);
    document.addEventListener("pointercancel", finishPointerDrag);
    return () => {
      document.removeEventListener("pointermove", handlePointerMove);
      document.removeEventListener("pointerup", finishPointerDrag);
      document.removeEventListener("pointercancel", finishPointerDrag);
    };
  }, [max, min, onChange, side]);

  const changeByKeyboard = (event: React.KeyboardEvent<HTMLDivElement>) => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    const increasesWidth = side === "left" ? event.key === "ArrowRight" : event.key === "ArrowLeft";
    onChange(Math.max(min, Math.min(max, value + (increasesWidth ? 16 : -16))));
  };

  return (
    <div
      className={`panel-resize-handle panel-resize-handle-${side}`}
      role="separator"
      aria-label={`调整${side === "left" ? "左侧" : "右侧"}面板宽度`}
      title={`拖动调整${side === "left" ? "左侧图库与筛选" : "右侧信息"}宽度`}
      aria-orientation="vertical"
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={Math.round(value)}
      tabIndex={0}
      onKeyDown={changeByKeyboard}
      onPointerDown={(event) => {
        event.preventDefault();
        dragRef.current = {
          pointerId: event.pointerId || 1,
          startX: Number.isFinite(event.clientX) ? event.clientX : 0,
          startWidth: value,
        };
        event.currentTarget.setPointerCapture?.(event.pointerId);
      }}
    />
  );
}

const GridWorkspace = memo(function GridWorkspace({
  assets,
  query,
  queryV1,
  queryKey,
  total,
  pageSize,
  scrollToIndex,
  onScrollToIndexApplied,
  refreshKey,
  gridColumns,
  active,
  activeAssetId,
  selectedAssetIds,
  assetOverrides,
  groupBy,
  semanticCatalog,
  onStartAssetDrag,
  onSelect,
  onToggleSelection,
  onOpen,
  onAssetContextMenu,
  onClearSelection,
  onUpdateRating,
  onUpdateColorLabel,
  favoriteAssetIds,
  onToggleFavorite,
  onError,
}: {
  assets: AssetListItem[];
  query: AssetQuery;
  queryV1: AssetQueryV1;
  queryKey: string;
  total: number;
  pageSize: number;
  scrollToIndex: number | null;
  onScrollToIndexApplied: () => void;
  refreshKey: number;
  gridColumns: number;
  active: AssetListItem | null;
  activeAssetId: number | null;
  selectedAssetIds: number[];
  assetOverrides: ReadonlyMap<number, Partial<AssetListItem>>;
  groupBy: AssetGroupBy;
  semanticCatalog: SemanticLabelDescriptor[];
  onStartAssetDrag: (asset: AssetListItem, event: React.PointerEvent<HTMLButtonElement>) => void;
  onSelect: (asset: AssetListItem, modifiers?: GridSelectionModifiers) => void;
  onToggleSelection: (asset: AssetListItem, modifiers?: GridSelectionModifiers) => void;
  onOpen: (asset: AssetListItem, resultIndex?: number) => void;
  onAssetContextMenu?: (asset: AssetListItem, event: React.MouseEvent<HTMLElement>) => void;
  onClearSelection: () => void;
  onUpdateRating: (assetId: number, rating: number) => void;
  onUpdateColorLabel: (assetId: number, colorLabel: ManualColorLabel | null) => void;
  favoriteAssetIds: Set<number>;
  onToggleFavorite: (assetId: number) => void;
  onError: (message: string) => void;
}) {
  if (groupBy === "none")
    return (
      <VirtualAssetGrid
        key={`${queryKey}:${refreshKey}`}
        query={query}
        queryV1={queryV1}
        queryKey={queryKey}
        refreshKey={refreshKey}
        pageSize={pageSize}
        total={total}
        scrollToIndex={scrollToIndex}
        onScrollToIndexApplied={onScrollToIndexApplied}
        initialAssets={assets}
        gridColumns={gridColumns}
        active={active}
        activeAssetId={activeAssetId}
        selectedAssetIds={selectedAssetIds}
        assetOverrides={assetOverrides}
        favoriteAssetIds={favoriteAssetIds}
        onStartAssetDrag={onStartAssetDrag}
        onSelect={onSelect}
        onToggleSelection={onToggleSelection}
        onOpen={(asset, resultIndex) => onOpen(asset, resultIndex)}
        onAssetContextMenu={onAssetContextMenu}
        onClearSelection={onClearSelection}
        onUpdateRating={onUpdateRating}
        onUpdateColorLabel={onUpdateColorLabel}
        onToggleFavorite={onToggleFavorite}
        onError={onError}
      />
    );
  return (
    <GroupedAssetGrid
      query={query}
      refreshKey={refreshKey}
      groupBy={groupBy}
      gridColumns={gridColumns}
      activeAssetId={activeAssetId}
      selectedAssetIds={selectedAssetIds}
      semanticCatalog={semanticCatalog}
      onStartAssetDrag={onStartAssetDrag}
      onSelect={onSelect}
      onToggleSelection={onToggleSelection}
      onOpen={onOpen}
      onAssetContextMenu={onAssetContextMenu}
      onClearSelection={onClearSelection}
      onUpdateRating={onUpdateRating}
      onUpdateColorLabel={onUpdateColorLabel}
      favoriteAssetIds={favoriteAssetIds}
      onToggleFavorite={onToggleFavorite}
    />
  );
});

function SinglePreview({
  entries,
  selected,
  controller,
  selectedAssetIds,
  windowKey,
  onSelect,
  onToggleSelection,
  onAssetContextMenu,
  onRequestWindow,
  onRequestWindowAt,
  onScrubNavigate,
  hintLabelByAssetId,
  onViewportMetricsChange,
  viewportWidth,
  viewportPitch,
  trackTotal,
}: {
  entries: PreviewStripEntry[];
  selected: AssetListItem | null;
  controller: PreviewController;
  selectedAssetIds: number[];
  windowKey: string;
  onSelect: (asset: AssetListItem, resultIndex?: number) => void;
  onToggleSelection: (asset: AssetListItem, modifiers?: SelectionModifiers) => void;
  onAssetContextMenu?: (asset: AssetListItem, event: React.MouseEvent<HTMLElement>) => void;
  onRequestWindow: (entry: PreviewStripEntry, direction: PreviewStripDirection) => void;
  onRequestWindowAt: (position: number) => void;
  /** Thumb scrubbing is browsing: make the photo under the thumb the photo on screen. */
  onScrubNavigate: (position: number) => void;
  /** Scrub bubble labels — the grid's sort context line, keyed by asset id. */
  hintLabelByAssetId: ReadonlyMap<number, string>;
  onViewportMetricsChange: (metrics: { width: number; pitch: number }) => void;
  viewportWidth: number;
  viewportPitch: number;
  /** Global result count for absolute-positioned tiles (ungrouped mode); null keeps the legacy windowed strip. */
  trackTotal: number | null;
}) {
  const filmstripRef = useRef<HTMLDivElement | null>(null);
  const activeAssetId = selected?.id ?? null;
  // Absolute mode: tiles are pinned to their result position through margins so
  // the scrollbar spans the whole result set and a thumb jump can land on any
  // photo (including the first and last) in one window load.
  const trackMode = trackTotal !== null && trackTotal > 0 && viewportPitch > 0;
  const hintTiles = useMemo(
    () =>
      entries.map((entry) => ({
        position: entry.position,
        label: hintLabelByAssetId.get(entry.asset.id) ?? entry.asset.fileName,
      })),
    [entries, hintLabelByAssetId],
  );
  const programmaticScrollTargetRef = useRef<number | null>(null);
  const setProgrammaticScrollLeft = useCallback((filmstrip: HTMLDivElement, next: number) => {
    if (filmstrip.scrollLeft === next) return;
    filmstrip.scrollLeft = next;
    const target = filmstrip.scrollLeft;
    programmaticScrollTargetRef.current = target;
    window.requestAnimationFrame(() => {
      if (programmaticScrollTargetRef.current === target) {
        programmaticScrollTargetRef.current = null;
      }
    });
  }, []);
  const previousWindowRef = useRef({
    firstPosition: entries[0]?.position ?? null,
    activeAssetId,
    windowKey,
    viewportPitch,
  });
  const requestedEdgesRef = useRef<Record<PreviewStripDirection, string | null>>({
    previous: null,
    next: null,
  });
  const requestedTargetRef = useRef<number | null>(null);
  const requestedExpiryTimerRef = useRef<number | null>(null);
  // While the thumb is being dragged (or was within the last moment) the strip
  // is user-owned: no effect may recentre the active tile, and the photo under
  // the thumb — not a re-render — decides what "current" means.
  const scrubGuardUntilRef = useRef(0);
  const scrubNavTimerRef = useRef<number | null>(null);
  const scrubNavTargetRef = useRef<number | null>(null);
  const lastWheelAtRef = useRef(Number.NEGATIVE_INFINITY);

  useEffect(
    () => () => {
      if (scrubNavTimerRef.current !== null) window.clearTimeout(scrubNavTimerRef.current);
      if (requestedExpiryTimerRef.current !== null) {
        window.clearTimeout(requestedExpiryTimerRef.current);
      }
    },
    [],
  );

  // React attaches wheel listeners passively, so preventDefault in JSX silently
  // fails while the native scroll fights the manual one. Own the listener so a
  // wheel press converts to horizontal panning exactly once, and so scrubbing
  // logic can tell a thumb drag from a wheel pan.
  useEffect(() => {
    const filmstrip = filmstripRef.current;
    if (!filmstrip) return undefined;
    const handleWheelNative = (event: WheelEvent) => {
      lastWheelAtRef.current = Date.now();
      const delta = Math.abs(event.deltaY) >= Math.abs(event.deltaX) ? event.deltaY : event.deltaX;
      if (delta === 0) return;
      event.preventDefault();
      filmstrip.scrollLeft += delta;
    };
    // A press starts a thumb drag: whatever happened before must not label the
    // scroll events that follow as wheel panning.
    const handlePointerDown = () => {
      lastWheelAtRef.current = Number.NEGATIVE_INFINITY;
    };
    filmstrip.addEventListener("wheel", handleWheelNative, { passive: false });
    filmstrip.addEventListener("mousedown", handlePointerDown, { passive: true });
    return () => {
      filmstrip.removeEventListener("wheel", handleWheelNative);
      filmstrip.removeEventListener("mousedown", handlePointerDown);
    };
  }, []);

  // A tile width can only come from a real tile button. While the window is
  // reloading the strip may briefly contain no buttons, and measuring the
  // filmstrip element itself in that moment treats the whole strip as one
  // giant tile: the inflated pitch collapses the preview window to the
  // fallback radius (7 tiles) and pins the row against the left edge.
  const measureFilmstrip = useCallback(() => {
    const filmstrip = filmstripRef.current;
    if (!filmstrip) return;
    const button = filmstrip.querySelector<HTMLButtonElement>("button");
    if (!button) return;
    const width = filmstrip.clientWidth || filmstrip.getBoundingClientRect().width;
    if (width <= 0) return;
    const style = window.getComputedStyle(filmstrip);
    const tileWidth =
      button.getBoundingClientRect().width ||
      button.offsetWidth ||
      Number.parseFloat(window.getComputedStyle(button).width) ||
      92;
    // Sub-pixel layout noise (87.988 vs 88.000 for the same 88px tile) makes
    // the measured pitch wobble between two values; at large result indexes the
    // scrollLeft→position mapping then drifts by whole photos and the bubble
    // names a different photo than the one the scrub lands on. Snap to a
    // 0.25px grid: the noise dies while genuine fractional pitches survive.
    const rawPitch = tileWidth + (Number.parseFloat(style.columnGap) || 5);
    const pitch = Math.round(rawPitch * 4) / 4;
    filmstrip.style.setProperty(
      "--filmstrip-edge-space",
      `${Math.max(0, (width - tileWidth) / 2)}px`,
    );
    onViewportMetricsChange({ width, pitch });
  }, [onViewportMetricsChange]);

  useLayoutEffect(() => {
    measureFilmstrip();
    const observer =
      typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measureFilmstrip);
    if (filmstripRef.current) observer?.observe(filmstripRef.current);
    window.addEventListener("resize", measureFilmstrip);
    return () => {
      observer?.disconnect();
      window.removeEventListener("resize", measureFilmstrip);
    };
  }, [measureFilmstrip]);

  useLayoutEffect(() => {
    // Tiles can mount after a window reload briefly emptied the strip; a
    // skipped measurement must not leave stale metrics behind once they are
    // back.
    if (entries.length > 0) measureFilmstrip();
  }, [entries, measureFilmstrip]);

  useLayoutEffect(() => {
    const filmstrip = filmstripRef.current;
    if (!filmstrip) return;
    const firstPosition = entries[0]?.position ?? null;
    const previous = previousWindowRef.current;
    const windowChanged = previous.windowKey !== windowKey;
    const activeChanged = previous.activeAssetId !== activeAssetId;
    const pitchChanged = previous.viewportPitch !== viewportPitch;
    if (
      // Absolute mode pins tiles to their result position, so a window slide
      // never moves the visible tiles and scrollLeft must not be compensated;
      // only the legacy in-flow strip needs the shift.
      !trackMode &&
      !windowChanged &&
      !activeChanged &&
      !pitchChanged &&
      previous.firstPosition !== null &&
      firstPosition !== null
    ) {
      setProgrammaticScrollLeft(
        filmstrip,
        filmstrip.scrollLeft + (previous.firstPosition - firstPosition) * viewportPitch,
      );
    }
    previousWindowRef.current = { firstPosition, activeAssetId, windowKey, viewportPitch };
  }, [activeAssetId, entries, setProgrammaticScrollLeft, trackMode, viewportPitch, windowKey]);

  useLayoutEffect(() => {
    if (activeAssetId === null) return;
    // The thumb owns the scroll position while it is being dragged — and for a
    // beat afterwards, so a scrub-driven photo switch does not steal it back.
    if (Date.now() < scrubGuardUntilRef.current) return;
    const filmstrip = filmstripRef.current;
    const activeButton = filmstrip?.querySelector<HTMLButtonElement>('button[aria-current="true"]');
    if (!filmstrip || !activeButton) return;
    const stripRect = filmstrip.getBoundingClientRect();
    const activeRect = activeButton.getBoundingClientRect();
    const activeCenter = activeRect.left + activeRect.width / 2;
    const stripCenter = stripRect.left + filmstrip.clientWidth / 2;
    setProgrammaticScrollLeft(filmstrip, filmstrip.scrollLeft + activeCenter - stripCenter);
  }, [activeAssetId, setProgrammaticScrollLeft, viewportPitch, viewportWidth, windowKey]);

  const handleFilmstripScroll = (filmstrip: HTMLDivElement) => {
    if (programmaticScrollTargetRef.current === filmstrip.scrollLeft) {
      programmaticScrollTargetRef.current = null;
      return;
    }
    programmaticScrollTargetRef.current = null;
    if (entries.length === 0 || viewportWidth <= 0 || viewportPitch <= 0) return;
    if (trackMode && trackTotal !== null) {
      // Absolute mode: the thumb maps straight onto the result index, so one
      // drag can run from the first photo to the last. Load the window around
      // the thumb whenever it leaves the loaded range; a skipped target always
      // lies inside the window requested last, so the thumb never lands blank.
      const radius = previewStripRadius({ width: viewportWidth, pitch: viewportPitch });
      const target = Math.min(
        trackTotal - 1,
        Math.max(0, Math.round(filmstrip.scrollLeft / viewportPitch)),
      );
      // A thumb drag is browsing: the photo under the thumb becomes the photo
      // on screen (trailing so a fast drag settles on one switch instead of one
      // per scroll event). Wheel panning just moves the strip and stays put.
      scrubGuardUntilRef.current = Date.now() + 900;
      if (Date.now() - lastWheelAtRef.current > 350) {
        scrubNavTargetRef.current = target;
        if (scrubNavTimerRef.current !== null) window.clearTimeout(scrubNavTimerRef.current);
        scrubNavTimerRef.current = window.setTimeout(() => {
          scrubNavTimerRef.current = null;
          const wanted = scrubNavTargetRef.current;
          if (wanted !== null) onScrubNavigate(wanted);
        }, 180);
      }
      // Coverage is per contiguous run: the kept active tile can sit far from
      // the loaded window, and that gap must not read as "loaded".
      const sorted = entries.map((entry) => entry.position).sort((left, right) => left - right);
      const runs: Array<[number, number]> = [];
      for (const position of sorted) {
        const lastRun = runs[runs.length - 1];
        if (lastRun && position === lastRun[1] + 1) lastRun[1] = position;
        else runs.push([position, position]);
      }
      const covered = runs.some(
        ([start, end]) =>
          target >= start + PREVIEW_STRIP_OVERSCAN && target <= end - PREVIEW_STRIP_OVERSCAN,
      );
      if (covered) {
        requestedTargetRef.current = null;
        return;
      }
      // A requested window comes back with PREVIEW_STRIP_OVERSCAN trimmed from
      // both ends, so only targets within radius - overscan of the pending
      // request are guaranteed to come back covered; anything wider must
      // re-request or the thumb parks on a gap that never loads. The ref also
      // expires: a request superseded mid-scrub must not block its own target
      // forever, which used to leave whole stretches of the strip blank.
      const dedupeRadius = Math.max(0, radius - PREVIEW_STRIP_OVERSCAN);
      if (
        requestedTargetRef.current !== null &&
        Math.abs(target - requestedTargetRef.current) <= dedupeRadius
      ) {
        return;
      }
      requestedTargetRef.current = target;
      if (requestedExpiryTimerRef.current !== null) {
        window.clearTimeout(requestedExpiryTimerRef.current);
      }
      requestedExpiryTimerRef.current = window.setTimeout(() => {
        requestedTargetRef.current = null;
        requestedExpiryTimerRef.current = null;
      }, 1500);
      onRequestWindowAt(target);
      return;
    }
    const clientWidth = filmstrip.clientWidth || viewportWidth;
    const measuredMaxScroll = filmstrip.scrollWidth - clientWidth;
    const maxScroll =
      measuredMaxScroll > 0 ? measuredMaxScroll : Math.max(0, (entries.length - 1) * viewportPitch);
    const prefetchDistance = Math.max(
      viewportPitch,
      (previewStripRadius({ width: viewportWidth, pitch: viewportPitch }) -
        PREVIEW_STRIP_OVERSCAN) *
        viewportPitch,
    );
    const requestWindow = (entry: PreviewStripEntry, direction: PreviewStripDirection) => {
      const requestKey = `${windowKey}:${direction}:${entry.asset.id}`;
      if (requestedEdgesRef.current[direction] === requestKey) return;
      requestedEdgesRef.current[direction] = requestKey;
      onRequestWindow(entry, direction);
    };
    const nearPrevious = filmstrip.scrollLeft <= prefetchDistance;
    const nearNext = maxScroll - filmstrip.scrollLeft <= prefetchDistance;
    if (nearPrevious && nearNext) {
      const activeEntry = entries.find((entry) => entry.asset.id === activeAssetId);
      const anchor = activeEntry ?? entries[Math.floor((entries.length - 1) / 2)];
      if (anchor) {
        const midpoint = (entries[0].position + entries[entries.length - 1].position) / 2;
        requestWindow(anchor, anchor.position < midpoint ? "next" : "previous");
      }
      return;
    }
    if (nearPrevious) requestWindow(entries[0], "previous");
    else requestedEdgesRef.current.previous = null;

    if (nearNext) requestWindow(entries[entries.length - 1], "next");
    else requestedEdgesRef.current.next = null;
  };

  return (
    <section className="single-workspace" tabIndex={-1}>
      {selected ? (
        <ZoomablePreview key={selected.id} asset={selected} controller={controller} />
      ) : (
        <div className="single-empty">没有可预览的图片</div>
      )}
      <div
        ref={filmstripRef}
        className="filmstrip"
        aria-label="胶片栏"
        onScroll={(event) => handleFilmstripScroll(event.currentTarget)}
      >
        {entries.map((entry, index) => {
          const asset = entry.asset;
          // Absolute mode: absorb the not-yet-loaded gaps as margins so each
          // tile keeps its true result position and the scrollbar spans the
          // whole result set even mid-scrub.
          const skippedBefore = entry.position - (index > 0 ? entries[index - 1].position + 1 : 0);
          const skippedAfter =
            trackMode && index === entries.length - 1 && trackTotal !== null
              ? Math.max(0, trackTotal - 1 - entry.position)
              : 0;
          const tileStyle =
            trackMode && (skippedBefore > 0 || skippedAfter > 0)
              ? {
                  marginLeft: skippedBefore > 0 ? `${skippedBefore * viewportPitch}px` : undefined,
                  marginRight: skippedAfter > 0 ? `${skippedAfter * viewportPitch}px` : undefined,
                }
              : undefined;
          return (
            <div className="filmstrip-tile" key={asset.id} style={tileStyle}>
              <button
                type="button"
                data-asset-id={asset.id}
                data-result-index={entry.resultIndex ?? undefined}
                className={[
                  selected?.id === asset.id ? "is-active" : "",
                  selectedAssetIds.includes(asset.id) ? "is-selected" : "",
                  asset.colorLabel ? "has-color-label" : "",
                  asset.colorLabel ? `color-label-${asset.colorLabel}` : "",
                  asset.rating > 0 ? "has-rating" : "",
                ]
                  .filter(Boolean)
                  .join(" ")}
                onClick={(event) => {
                  if (event.ctrlKey || event.metaKey || event.shiftKey) {
                    onToggleSelection(asset, {
                      ctrlKey: event.ctrlKey,
                      metaKey: event.metaKey,
                      shiftKey: event.shiftKey,
                      resultIndex: entry.resultIndex ?? undefined,
                    });
                  } else {
                    onSelect(asset, entry.resultIndex ?? undefined);
                  }
                }}
                aria-label={asset.fileName}
                aria-current={selected?.id === asset.id ? "true" : undefined}
                aria-pressed={selectedAssetIds.includes(asset.id)}
                onContextMenu={(event) => onAssetContextMenu?.(asset, event)}
              >
                <Thumbnail asset={asset} />
              </button>
              <span className="filmstrip-rating-row">
                <RatingBadge rating={asset.rating} className="filmstrip-rating-badge" />
              </span>
            </div>
          );
        })}
      </div>
      <FilmstripScrollHint
        scrollHostRef={filmstripRef}
        tiles={hintTiles}
        tilePitch={viewportPitch}
        totalCount={trackTotal}
      />
    </section>
  );
}

function ZoomablePreview({
  asset,
  controller,
}: {
  asset: AssetListItem;
  controller: PreviewController;
}) {
  const {
    stageRef,
    thumbnailSource,
    displaySource,
    loadState,
    originalState,
    naturalSize,
    displayScale,
    dragging,
    onWheel,
    onPointerDown,
    onPointerMove,
    onPointerUp,
    onPointerCancel,
    onDoubleClick,
    onImageLoad,
    retryScreenPreview,
    onScreenError,
    onOriginalError,
    retryOriginalPreview,
  } = controller;

  const scaledWidth = naturalSize.width * displayScale;
  const scaledHeight = naturalSize.height * displayScale;
  const previewImageStyle: CSSProperties = {
    width: `${scaledWidth}px`,
    height: `${scaledHeight}px`,
    left: `calc(50% ${controller.offset.x < 0 ? "-" : "+"} ${Math.abs(controller.offset.x)}px)`,
    top: `calc(50% ${controller.offset.y < 0 ? "-" : "+"} ${Math.abs(controller.offset.y)}px)`,
    marginLeft: `${-scaledWidth / 2}px`,
    marginTop: `${-scaledHeight / 2}px`,
  };

  return (
    <div className="single-canvas">
      <div
        ref={stageRef}
        className={`zoom-stage${dragging ? " is-dragging" : ""}`}
        onWheel={onWheel}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerCancel}
        onLostPointerCapture={onPointerCancel}
        onDoubleClick={onDoubleClick}
      >
        {thumbnailSource && displaySource && displaySource !== thumbnailSource ? (
          <img
            className="preview-image is-thumbnail"
            src={thumbnailSource}
            alt=""
            draggable={false}
            style={previewImageStyle}
          />
        ) : null}
        {displaySource ? (
          <img
            className={`preview-image${displaySource === thumbnailSource ? " is-thumbnail" : ""}`}
            // Keep one node per asset so a tier change only swaps `src`.  A fresh
            // node starts empty, which would expose the blurry placeholder for a
            // frame while the pre-decoded original is painted.
            key={controller.assetVersionKey}
            src={displaySource}
            alt={asset.fileName}
            draggable={false}
            style={previewImageStyle}
            onLoad={
              displaySource === thumbnailSource
                ? undefined
                : (event) =>
                    onImageLoad({
                      width: event.currentTarget.naturalWidth,
                      height: event.currentTarget.naturalHeight,
                    })
            }
            onError={
              displaySource === controller.originalSource
                ? () => onOriginalError(asset.id, controller.assetVersionKey, displaySource)
                : displaySource === controller.screenSource
                  ? onScreenError
                  : undefined
            }
          />
        ) : (
          // The placeholder has to occupy the same box as the preview.  Filling
          // the whole stage instead makes every switch pop from the previous fit
          // size up to the stage and back down to the new fit size.
          <div
            className="preview-thumbnail-fallback"
            style={naturalSize.width > 1 && naturalSize.height > 1 ? previewImageStyle : undefined}
          >
            <Thumbnail asset={asset} />
          </div>
        )}
        {!controller.originalSource && loadState === "loading" ? (
          <span className="preview-loading">正在加载预览…</span>
        ) : null}
        {!controller.originalSource && loadState === "error" ? (
          <>
            <span className="preview-error" role="alert">
              无法加载高清预览，当前显示缩略图
            </span>
            <div className="workflow-actions">
              <button type="button" onClick={retryScreenPreview}>
                重试预览
              </button>
            </div>
          </>
        ) : null}
        {originalState === "loading" ? (
          <span className="preview-loading">正在加载原图…</span>
        ) : null}
        {originalState === "error" ? (
          <>
            <span className="preview-error" role="alert">
              原图加载失败，当前显示{controller.screenSource ? "屏幕预览" : "缩略图"}
            </span>
            <div className="workflow-actions">
              <button type="button" onClick={retryOriginalPreview}>
                重试原图
              </button>
            </div>
          </>
        ) : null}
      </div>
      <div className="single-caption">
        <strong>{asset.fileName}</strong>
        <span>{asset.width && asset.height ? `${asset.width} × ${asset.height}` : "尺寸未知"}</span>
      </div>
    </div>
  );
}

function GridLoading() {
  return (
    <div className="grid-loading" aria-label="正在加载图库">
      {Array.from({ length: 12 }, (_, index) => (
        <span key={index} />
      ))}
    </div>
  );
}

type FilterCondition = {
  id: string;
  label: string;
  value: string;
  remove: (filter: AssetFilter) => AssetFilter;
};

type StringFilterField =
  "primaryCategories" | "auxiliaryTags" | "toneLabels" | "colorCategories" | "saturationLevels";

function FilterConditionsPopover({
  conditions,
  onClear,
  onRemove,
}: {
  conditions: FilterCondition[];
  onClear: () => void;
  onRemove: (condition: FilterCondition) => void;
}) {
  return (
    <div
      id="filter-conditions-popover"
      className="filter-conditions-popover"
      role="dialog"
      aria-label="当前条件"
    >
      <div className="filter-conditions-header">
        <strong>当前条件</strong>
        <button
          type="button"
          className="filter-conditions-clear"
          onClick={onClear}
          disabled={conditions.length === 0}
        >
          清除筛选
        </button>
      </div>
      {conditions.length > 0 ? (
        <div className="filter-condition-list">
          {conditions.map((condition) => (
            <div className="filter-condition" key={condition.id}>
              <span className="filter-condition-value">
                <strong>{condition.label}</strong>
                <span>{condition.value}</span>
              </span>
              <button
                type="button"
                className="filter-condition-remove"
                aria-label={`移除筛选条件：${condition.label} ${condition.value}`}
                onClick={() => onRemove(condition)}
              >
                ×
              </button>
            </div>
          ))}
        </div>
      ) : (
        <p className="filter-conditions-empty">当前没有筛选条件</p>
      )}
    </div>
  );
}

function buildFilterConditions(
  filter: AssetFilter,
  catalog: SemanticLabelDescriptor[],
  collections: CollectionSummary[],
): FilterCondition[] {
  const conditions: FilterCondition[] = [];

  if (filter.search) {
    conditions.push({
      id: "search",
      label: "搜索",
      value: filter.search,
      remove: (current) => ({ ...current, search: null }),
    });
  }

  appendStringFilterConditions(
    conditions,
    filter,
    "primaryCategories",
    "拍摄题材",
    "primary",
    catalog,
  );
  appendStringFilterConditions(conditions, filter, "auxiliaryTags", "辅助标签", "tag", catalog);
  appendStringFilterConditions(conditions, filter, "colorCategories", "主色", "color", catalog);

  for (const value of filter.excludedAuxiliaryTags ?? []) {
    conditions.push({
      id: `excluded-subject:${value}`,
      label: "排除主体",
      value: classificationValueLabel(value, "tag", catalog),
      remove: (current) => ({
        ...current,
        excludedAuxiliaryTags: (current.excludedAuxiliaryTags ?? []).filter(
          (item) => item !== value,
        ),
      }),
    });
  }

  const ratingThreshold = filter.ratings.length > 0 ? Math.max(...filter.ratings) : null;
  if (ratingThreshold !== null) {
    const comparison = filter.ratingComparison ?? "gte";
    conditions.push({
      id: "rating",
      label: "星级",
      value:
        ratingThreshold === 0 && comparison === "eq"
          ? "未评级"
          : `${ratingThreshold} 星${comparison === "gte" ? "及以上" : comparison === "lte" ? "及以下" : ""}`,
      remove: (current) => ({
        ...current,
        ratings: [],
        ratingComparison: "gte",
      }),
    });
  }

  if (filter.unlabeledOnly) {
    conditions.push({
      id: "unlabeled",
      label: "色标",
      value: "无色标",
      remove: (current) => ({ ...current, unlabeledOnly: false }),
    });
  }

  if (filter.excludedCollectionId != null) {
    const id = filter.excludedCollectionId;
    conditions.push({
      id: "excluded-collection",
      label: "排除收藏夹",
      value: collections.find((collection) => collection.id === id)?.name ?? String(id),
      remove: (current) => ({ ...current, excludedCollectionId: null }),
    });
  }

  const shapeLabels: Record<string, string> = {
    landscape: "横向",
    portrait: "纵向",
    square: "方形",
  };
  for (const value of filter.orientations ?? []) {
    conditions.push({
      id: `orientation:${value}`,
      label: "方向",
      value: shapeLabels[value],
      remove: (current) => ({
        ...current,
        orientations: (current.orientations ?? []).filter((item) => item !== value),
      }),
    });
  }
  for (const value of filter.aspectRatios ?? []) {
    conditions.push({
      id: `aspect:${value}`,
      label: "宽高比",
      value,
      remove: (current) => ({
        ...current,
        aspectRatios: (current.aspectRatios ?? []).filter((item) => item !== value),
      }),
    });
  }
  for (const value of filter.formats ?? []) {
    conditions.push({
      id: `format:${value}`,
      label: "格式",
      value: value.toUpperCase(),
      remove: (current) => ({
        ...current,
        formats: (current.formats ?? []).filter((item) => item !== value),
      }),
    });
  }
  if (filter.minLongEdge != null || filter.maxLongEdge != null) {
    conditions.push({
      id: "long-edge",
      label: "长边",
      value: `${formatFilterRange(filter.minLongEdge ?? null, filter.maxLongEdge ?? null)} 像素`,
      remove: (current) => ({ ...current, minLongEdge: null, maxLongEdge: null }),
    });
  }
  if (filter.capturedTimeFrom || filter.capturedTimeTo) {
    conditions.push({
      id: "capture-time",
      label: "拍摄时段",
      value: `${filter.capturedTimeFrom ?? "00:00"} — ${filter.capturedTimeTo ?? "23:59"}`,
      remove: (current) => ({ ...current, capturedTimeFrom: null, capturedTimeTo: null }),
    });
  }

  for (const colorLabel of filter.colorLabels) {
    const label =
      MANUAL_COLOR_LABEL_OPTIONS.find((option) => option.id === colorLabel)?.label ?? colorLabel;
    conditions.push({
      id: `color-label:${colorLabel}`,
      label: "色标",
      value: label,
      remove: (current) => ({
        ...current,
        colorLabels: current.colorLabels.filter((value) => value !== colorLabel),
      }),
    });
  }

  appendRangeCondition(conditions, filter, "brightnessMin", "brightnessMax", "亮度");
  appendRangeCondition(conditions, filter, "saturationMin", "saturationMax", "饱和度");

  if (filter.capturedFrom || filter.capturedTo) {
    conditions.push({
      id: "capture-date",
      label: "拍摄日期",
      value: formatDateCondition(filter.capturedFrom, filter.capturedTo),
      remove: (current) => ({ ...current, capturedFrom: null, capturedTo: null }),
    });
  }

  const captureMetadata = normalizeCaptureMetadataFilter(filter.captureMetadata);
  for (const field of CAPTURE_METADATA_FIELDS) {
    for (const value of captureMetadata[field]) {
      conditions.push({
        id: `capture-metadata:${field}:${value}`,
        label: CAPTURE_METADATA_FIELD_LABELS[field],
        value: captureMetadataValueLabel(field, value),
        remove: (current) => {
          const currentMetadata = normalizeCaptureMetadataFilter(current.captureMetadata);
          return {
            ...current,
            captureMetadata: {
              ...currentMetadata,
              [field]: currentMetadata[field].filter((item) => item !== value),
            },
          };
        },
      });
    }
  }

  if (filter.colorHueCenter !== null && filter.colorHueWidth !== null) {
    const start = normalizeHue(filter.colorHueCenter - filter.colorHueWidth / 2);
    const end = normalizeHue(filter.colorHueCenter + filter.colorHueWidth / 2);
    conditions.push({
      id: "color-hue-range",
      label: "颜色范围",
      value: `${formatHue(start)}° — ${formatHue(end)}°（宽度 ${formatHue(filter.colorHueWidth)}°；${colorHueFilterSummary(filter.colorHueStrictness)}）`,
      remove: (current) => ({ ...current, colorHueCenter: null, colorHueWidth: null }),
    });
  }

  if (filter.analysisStatus) {
    const statusLabel = {
      not_analyzed: "尚未语义分析",
      failed: "分析失败",
      completed: "分析完成",
    }[filter.analysisStatus];
    conditions.push({
      id: "analysis-status",
      label: "分析状态",
      value: statusLabel,
      remove: (current) => ({ ...current, analysisStatus: null }),
    });
  }

  return conditions;
}

function appendStringFilterConditions(
  conditions: FilterCondition[],
  filter: AssetFilter,
  field: StringFilterField,
  label: string,
  kind: ClassificationValueKind,
  catalog: SemanticLabelDescriptor[],
) {
  for (const value of filter[field]) {
    conditions.push({
      id: `${field}:${value}`,
      label,
      value: classificationValueLabel(value, kind, catalog),
      remove: (current) => ({
        ...current,
        [field]: current[field].filter((item) => item !== value),
      }),
    });
  }
}

function appendRangeCondition(
  conditions: FilterCondition[],
  filter: AssetFilter,
  minField: "brightnessMin" | "saturationMin",
  maxField: "brightnessMax" | "saturationMax",
  label: string,
) {
  const min = filter[minField];
  const max = filter[maxField];
  if (min === null && max === null) return;

  conditions.push({
    id: `${minField}:${maxField}`,
    label,
    value: formatFilterRange(min, max),
    remove: (current) => ({ ...current, [minField]: null, [maxField]: null }),
  });
}

function formatFilterRange(min: number | null, max: number | null) {
  const format = (value: number) => String(Number(value.toFixed(2)));
  if (min !== null && max !== null) return `${format(min)} — ${format(max)}`;
  if (min !== null) return `≥ ${format(min)}`;
  return `≤ ${format(max ?? 0)}`;
}

function formatDateCondition(from: string | null, to: string | null) {
  const format = (value: string | null, fallback: string) =>
    value ? value.slice(0, 10).replace(/-/g, "/") : fallback;
  return `${format(from, "最早")} — ${format(to, "最近")}`;
}

function normalizeHue(value: number) {
  return ((value % 360) + 360) % 360;
}

function formatHue(value: number) {
  return String(Math.round(normalizeHue(value)));
}

function isCollectionDescendant(
  candidateId: number,
  ancestorId: number,
  collections: CollectionSummary[],
) {
  const byId = new Map(collections.map((collection) => [collection.id, collection]));
  let current = byId.get(candidateId)?.parentCollectionId ?? null;
  while (current !== null) {
    if (current === ancestorId) return true;
    current = byId.get(current)?.parentCollectionId ?? null;
  }
  return false;
}
function countActiveFilters(filter: AssetFilter) {
  const captureMetadata = normalizeCaptureMetadataFilter(filter.captureMetadata);
  return (
    Number(Boolean(filter.search)) +
    filter.primaryCategories.length +
    filter.auxiliaryTags.length +
    (filter.excludedAuxiliaryTags?.length ?? 0) +
    filter.colorCategories.length +
    filter.ratings.length +
    filter.colorLabels.length +
    Number(!!filter.unlabeledOnly) +
    Number(filter.excludedCollectionId != null) +
    (filter.orientations?.length ?? 0) +
    (filter.aspectRatios?.length ?? 0) +
    (filter.formats?.length ?? 0) +
    Number(filter.minLongEdge != null || filter.maxLongEdge != null) +
    Number(!!filter.capturedTimeFrom || !!filter.capturedTimeTo) +
    Number(filter.colorHueCenter !== null && filter.colorHueWidth !== null) +
    Number(filter.brightnessMin !== null || filter.brightnessMax !== null) +
    Number(filter.saturationMin !== null || filter.saturationMax !== null) +
    Number(Boolean(filter.capturedFrom || filter.capturedTo)) +
    CAPTURE_METADATA_FIELDS.reduce((count, field) => count + captureMetadata[field].length, 0) +
    Number(Boolean(filter.analysisStatus))
  );
}

function pendingSemanticProgress(
  jobId: string,
  libraryId: number,
  status: SemanticRuntimeStatus | null,
): SemanticProgress {
  return {
    jobId,
    libraryId,
    status: "queued",
    total: 0,
    processed: 0,
    completed: 0,
    failed: 0,
    skipped: 0,
    currentAssetId: null,
    currentPath: null,
    executionBackend: status?.selectedBackend ?? "cpu",
    modelName: status?.model.name ?? "语义模型",
    modelVersion: status?.model.version ?? "",
    error: null,
  };
}

function messageFrom(reason: unknown): string {
  if (reason instanceof Error) return reason.message;
  if (typeof reason === "string") return reason;
  return "发生未知错误，请查看应用日志。";
}
