import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";

import type {
  AssetDetail,
  AssetGroupField,
  AssetGroupPage,
  AssetGridItem,
  AssetPage,
  AssetQuery,
  AssetQueryV1,
  CaptureMetadataField,
  CaptureMetadataOption,
  BrowseNode,
  CollectionDeleteMode,
  CollectionDetail,
  CollectionMembershipMutation,
  CollectionSummary,
  ClassificationFieldDescriptor,
  CopyExportJobView,
  CopyExportNamePreset,
  CopyExportNamePreview,
  CopyExportPreflight,
  CopyExportReconcileDecision,
  CopyExportRules,
  CopyExportRuntimeStatus,
  CopyExportStartResponse,
  CreateOrganizationPlanV2Request,
  DuplicateGroup,
  EditExportPlan,
  EditExportResult,
  EditRecipe,
  EditRollbackPlan,
  FaceFeatureStatus,
  GpuCapabilities,
  FolderSummary,
  LibrarySummary,
  LibraryRelinkProgress,
  LocalSearchResponse,
  OrganizationIssue,
  OrganizationPlan,
  OrganizationPlanScopeV2,
  OrganizationPlanSummaryV2,
  OrganizationPlanRequest,
  OrganizationPlanV2,
  RecentCopyExportJob,
  RecentOrganizationPlanV2,
  ScanProgress,
  SemanticGroupSummary,
  SemanticLabelDescriptor,
  SemanticProgress,
  SemanticRuntimeStatus,
  SubjectRuntimeStatus,
  SimilarAsset,
  SimilarAssetSearchResponse,
  SimilarityDimension,
  SimilarityClusterResponse,
  WorkflowAsset,
  TargetParentGrantResponse,
} from "./types";
import { assetQueryFromV1 } from "./query";
import type { VisualFixture } from "./test/visual-fixture";

const desktopRuntime = isTauri();

export function isDesktopRuntime(): boolean {
  return desktopRuntime;
}

const loadVisualFixture = import.meta.env.DEV
  ? async (): Promise<LoadedVisualFixture | null> => {
      const tools = await import("./test/visual-fixture");
      const fixture = tools.visualFixtureFromSearch(window.location.search);
      return fixture ? { fixture, tools } : null;
    }
  : null;
let visualFixturePromise: Promise<LoadedVisualFixture | null> | null = null;

interface LoadedVisualFixture {
  fixture: VisualFixture;
  tools: typeof import("./test/visual-fixture");
}

function getVisualFixture(): Promise<LoadedVisualFixture | null> {
  visualFixturePromise ??= loadVisualFixture?.() ?? Promise.resolve(null);
  return visualFixturePromise;
}

export async function chooseLibraryFolder(): Promise<string | null> {
  if (!desktopRuntime) return null;
  const selection = await open({
    directory: true,
    multiple: false,
    title: "选择要导入的图片文件夹",
  });
  return typeof selection === "string" ? selection : null;
}

export async function chooseRelinkFolder(): Promise<string | null> {
  const visual = await getVisualFixture();
  if (visual) return `${visual.fixture.libraries[0].sourcePath}（新位置）`;
  if (!desktopRuntime) return null;
  const selection = await open({
    directory: true,
    multiple: false,
    title: "选择图库的新目录",
  });
  return typeof selection === "string" ? selection : null;
}

export async function chooseOrganizationTargetFolder(): Promise<string | null> {
  if (!desktopRuntime) return null;
  const selection = await open({
    directory: true,
    multiple: false,
    title: "选择整理预览目标根目录（不会创建目录）",
  });
  return typeof selection === "string" ? selection : null;
}

export async function grantOrganizationTargetParent(
  path: string,
): Promise<TargetParentGrantResponse> {
  if (!desktopRuntime) throw new Error("选择整理目标仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<TargetParentGrantResponse>("grant_organization_target_parent", { path });
}

export async function createOrganizationPlanV2(
  request: CreateOrganizationPlanV2Request,
): Promise<OrganizationPlanSummaryV2> {
  if (!desktopRuntime) throw new Error("整理预览仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<OrganizationPlanSummaryV2>("create_organization_plan_v2", { ...request });
}

export async function previewCopyExportNames(
  scope: OrganizationPlanScopeV2,
  rules: CopyExportRules,
  limit = 3,
): Promise<CopyExportNamePreview[]> {
  if (!desktopRuntime) return [];
  return invoke<CopyExportNamePreview[]>("preview_copy_export_names", { scope, rules, limit });
}

export async function listCopyExportNamePresets(): Promise<CopyExportNamePreset[]> {
  if (!desktopRuntime) return [];
  return invoke<CopyExportNamePreset[]>("list_copy_export_name_presets");
}

export async function saveCopyExportNamePresets(
  presets: CopyExportNamePreset[],
): Promise<CopyExportNamePreset[]> {
  if (!desktopRuntime) return presets;
  return invoke<CopyExportNamePreset[]>("save_copy_export_name_presets", { presets });
}

export async function readOrganizationPlanV2(
  planId: string,
  itemPage = 1,
  itemPageSize = 100,
): Promise<OrganizationPlanV2> {
  if (!desktopRuntime) throw new Error("读取整理预览仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<OrganizationPlanV2>("read_organization_plan_v2", {
    planId,
    itemPage,
    itemPageSize,
  });
}

export async function listRecentOrganizationPlansV2(
  limit = 20,
): Promise<RecentOrganizationPlanV2[]> {
  if (!desktopRuntime) throw new Error("读取整理历史仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<RecentOrganizationPlanV2[]>("list_recent_organization_plans", { limit });
}

export async function preflightCopyExport(
  resourceId: string,
  operation: CopyExportPreflight["operation"],
): Promise<CopyExportPreflight> {
  if (!desktopRuntime) throw new Error("安全复制仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<CopyExportPreflight>("copy_export_preflight", { resourceId, operation });
}

export async function startCopyExport(
  planId: string,
  authorizationToken: string,
): Promise<CopyExportStartResponse> {
  if (!desktopRuntime) throw new Error("安全复制仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<CopyExportStartResponse>("copy_export_start", { planId, authorizationToken });
}

export async function getCopyExportJob(
  jobId: string,
  itemPage = 1,
  itemPageSize = 100,
): Promise<CopyExportJobView | null> {
  if (!desktopRuntime) throw new Error("读取复制任务仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<CopyExportJobView | null>("copy_export_get_job", {
    jobId,
    itemPage,
    itemPageSize,
  });
}

export async function listRecentCopyExportJobs(limit = 20): Promise<RecentCopyExportJob[]> {
  if (!desktopRuntime) throw new Error("读取复制任务仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<RecentCopyExportJob[]>("copy_export_list_recent_jobs", { limit });
}

export async function cancelCopyExport(jobId: string): Promise<boolean> {
  if (!desktopRuntime) throw new Error("取消复制任务仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<boolean>("copy_export_cancel", { jobId });
}

export async function getCopyExportRuntimeStatus(
  jobId: string,
): Promise<CopyExportRuntimeStatus | null> {
  if (!desktopRuntime) throw new Error("读取复制进度仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<CopyExportRuntimeStatus | null>("copy_export_runtime_status", { jobId });
}

export async function previewCopyExportResume(jobId: string): Promise<CopyExportPreflight> {
  if (!desktopRuntime) throw new Error("恢复复制任务仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<CopyExportPreflight>("copy_export_resume_preview", { jobId });
}

export async function resumeCopyExport(
  jobId: string,
  authorizationToken: string,
): Promise<CopyExportStartResponse> {
  if (!desktopRuntime) throw new Error("恢复复制任务仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<CopyExportStartResponse>("copy_export_resume", { jobId, authorizationToken });
}

export async function reconcileCopyExportItem(
  jobId: string,
  ordinal: number,
  decision: CopyExportReconcileDecision,
): Promise<void> {
  if (!desktopRuntime) throw new Error("核对复制任务仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<void>("copy_export_reconcile_item", { jobId, ordinal, decision });
}

export async function previewCopyExportRollback(jobId: string): Promise<CopyExportPreflight> {
  if (!desktopRuntime) throw new Error("撤销复制仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<CopyExportPreflight>("copy_export_rollback_preview", { jobId });
}

export async function confirmCopyExportRollback(
  jobId: string,
  authorizationToken: string,
): Promise<CopyExportStartResponse> {
  if (!desktopRuntime) throw new Error("撤销复制仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<CopyExportStartResponse>("copy_export_confirm_rollback", {
    jobId,
    authorizationToken,
  });
}

export async function validateOrganizationRules(
  request: OrganizationPlanRequest,
): Promise<OrganizationIssue[]> {
  if (!desktopRuntime) return [];
  return invoke<OrganizationIssue[]>("validate_organization_rules", { request });
}

export async function previewOrganizationPlan(
  request: OrganizationPlanRequest,
): Promise<OrganizationPlan> {
  if (!desktopRuntime) {
    return {
      summary: {
        planId: "browser-preview",
        libraryId: request.libraryId,
        sourceRoot: "",
        targetRoot: request.targetRoot,
        scope: request.scope,
        itemCount: 0,
        conflictCount: 0,
        errorCount: 0,
        warningCount: 0,
        estimatedBytes: 0,
        targetAvailableBytes: null,
        generatedAt: new Date().toISOString(),
        status: "empty",
        sourceSnapshot: "",
        rules: request.rules,
      },
      items: [],
      tree: {
        name: request.targetRoot || "目标根目录",
        relativePath: "",
        fileCount: 0,
        byteCount: 0,
        children: [],
      },
    };
  }
  return invoke<OrganizationPlan>("preview_organization_plan", { request });
}

export async function getOrganizationPlan(planId: string) {
  if (!desktopRuntime) return null;
  return invoke("get_organization_plan", { planId });
}

export async function listOrganizationIssues(planId: string): Promise<OrganizationIssue[]> {
  if (!desktopRuntime) return [];
  return invoke<OrganizationIssue[]>("list_organization_issues", { planId });
}

export async function exportOrganizationManifest(
  plan: OrganizationPlan,
  format: "json" | "csv",
): Promise<string | null> {
  if (!desktopRuntime) return null;
  const outputPath = await save({
    title: `导出整理预览清单（${format.toUpperCase()}）`,
    defaultPath: `photo-organization-dry-run.${format}`,
    filters: [{ name: format.toUpperCase(), extensions: [format] }],
  });
  if (!outputPath) return null;
  await invoke("export_organization_manifest", {
    plan,
    outputPath,
    format,
  });
  return outputPath;
}

export async function discardOrganizationPlan(planId: string): Promise<void> {
  if (!desktopRuntime) return;
  await invoke("discard_organization_plan", { planId });
}

export async function waitForCatalogReady(): Promise<void> {
  if (!desktopRuntime) return;
  await invoke<void>("wait_for_catalog_ready");
}

export async function fetchLibraries(): Promise<LibrarySummary[]> {
  const visual = await getVisualFixture();
  if (visual?.fixture.startupError) throw new Error(visual.fixture.startupError);
  if (visual) return visual.fixture.libraries;
  if (!desktopRuntime) return [];
  return invoke<LibrarySummary[]>("list_libraries");
}

export async function fetchAssets(query: AssetQueryV1): Promise<AssetPage> {
  const pageSize = query.pageSize;
  const visual = await getVisualFixture();
  if (visual) {
    return visual.tools.fixtureAssetPage(visual.fixture, {
      sort: query.sort,
      sortColor: query.sortColor,
      direction: query.direction,
      page: query.page,
      pageSize,
      filter: query.filter,
    });
  }
  if (!desktopRuntime) {
    return { items: [], total: 0, page: query.page, pageSize };
  }
  return invoke<AssetPage>("query_assets", {
    query: assetQueryFromV1({ ...query, pageSize }),
  });
}

export async function fetchCaptureMetadataOptions(
  query: AssetQueryV1,
  field: CaptureMetadataField,
): Promise<CaptureMetadataOption[]> {
  const fullQuery = assetQueryFromV1({ ...query, page: 1, pageSize: 120 });
  const visual = await getVisualFixture();
  if (visual) return visual.tools.fixtureCaptureMetadataOptions(visual.fixture, fullQuery, field);
  if (!desktopRuntime) return [];
  return invoke<CaptureMetadataOption[]>("query_capture_metadata_options", {
    query: fullQuery,
    field,
  });
}

export async function fetchMatchingAssetIds(query: AssetQueryV1): Promise<number[]> {
  const visual = await getVisualFixture();
  if (visual) return visual.tools.fixtureMatchingAssetIds(visual.fixture, assetQueryFromV1(query));
  if (!desktopRuntime) return [];
  return invoke<number[]>("query_matching_asset_ids", { query: assetQueryFromV1(query) });
}

export async function fetchSubjectCounts(query: AssetQueryV1): Promise<SemanticGroupSummary[]> {
  const visual = await getVisualFixture();
  if (visual) return visual.tools.fixtureSubjectCounts(visual.fixture, assetQueryFromV1(query));
  if (!desktopRuntime) return [];
  return invoke<SemanticGroupSummary[]>("query_subject_counts", { query: assetQueryFromV1(query) });
}

export async function fetchAssetMembership(
  query: AssetQuery,
  assetId: number,
): Promise<AssetGridItem | null> {
  if (!desktopRuntime) return null;
  return invoke<AssetGridItem | null>("query_asset_membership", { query, assetId });
}

export async function fetchAssetPosition(
  query: AssetQuery,
  assetId: number,
): Promise<number | null> {
  if (!desktopRuntime) return null;
  return invoke<number | null>("query_asset_position", { query, assetId });
}

export async function fetchAssetNeighbor(
  query: AssetQuery,
  assetId: number,
  direction: "next" | "previous",
): Promise<AssetGridItem | null> {
  if (!desktopRuntime) {
    const visual = await getVisualFixture();
    return visual
      ? visual.tools.fixtureAssetNeighbor(visual.fixture, query, assetId, direction)
      : null;
  }
  return invoke<AssetGridItem | null>("query_asset_neighbor", { query, assetId, direction });
}

export async function fetchAssetGroups(
  query: AssetQuery,
  groupBy: AssetGroupField,
  page = 1,
  pageSize = 100,
): Promise<AssetGroupPage> {
  if (!desktopRuntime) return { groups: [], groupCount: 0, globalUniqueTotal: 0, page, pageSize };
  return invoke<AssetGroupPage>("query_asset_groups", { query, groupBy, page, pageSize });
}

export async function fetchAssetsInGroup(
  query: AssetQuery,
  groupBy: AssetGroupField,
  groupKey: string,
  page = 1,
  pageSize = 120,
): Promise<AssetPage> {
  if (!desktopRuntime) return { items: [], total: 0, page, pageSize };
  return invoke<AssetPage>("query_assets_in_group", { query, groupBy, groupKey, page, pageSize });
}

export async function fetchClassificationRegistry(): Promise<ClassificationFieldDescriptor[]> {
  if (!desktopRuntime) return [];
  return invoke<ClassificationFieldDescriptor[]>("get_classification_registry");
}

export async function fetchAssetDetail(assetId: number): Promise<AssetDetail | null> {
  if (!desktopRuntime) return null;
  return invoke<AssetDetail>("get_asset_detail", { assetId });
}

export async function updateClassificationOverride(
  assetId: number,
  field: string,
  value: string | string[] | null,
): Promise<AssetDetail | null> {
  if (!desktopRuntime) return null;
  return invoke<AssetDetail>("update_classification_override", {
    assetId,
    field,
    value,
  });
}

export async function updateAssetRating(
  assetId: number,
  rating: number,
): Promise<AssetDetail | null> {
  if (!desktopRuntime) return null;
  return invoke<AssetDetail>("update_asset_rating", { assetId, rating });
}

export async function applyBatchRating(
  assetIds: number[],
  change: { rating: number } | { delta: number },
): Promise<void> {
  if (!desktopRuntime) return;
  return invoke<void>("apply_batch_rating", { assetIds, change });
}

export async function updateAssetColorLabel(
  assetId: number,
  colorLabel: string | null,
): Promise<AssetDetail | null> {
  if (!desktopRuntime) return null;
  return invoke<AssetDetail>("update_asset_color_label", { assetId, colorLabel });
}

export async function updateTagOverride(
  assetId: number,
  tagId: string,
  state: "add" | "remove" | null,
): Promise<AssetDetail | null> {
  if (!desktopRuntime) return null;
  return invoke<AssetDetail>("update_tag_override", {
    assetId,
    tagId,
    state,
  });
}

export async function restoreAutoClassification(
  assetId: number,
  field?: string,
): Promise<AssetDetail | null> {
  if (!desktopRuntime) return null;
  return invoke<AssetDetail>("restore_auto_classification", {
    assetId,
    field: field ?? null,
  });
}

export async function batchUpdateClassification(
  assetIds: number[],
  field: string,
  value: string | string[],
): Promise<number> {
  if (!desktopRuntime) return 0;
  return invoke<number>("batch_update_classification", { assetIds, field, value });
}

export async function startLibraryScan(
  rootPath: string,
  options: {
    includeSubfolders?: boolean;
    includeSubfolderImages?: boolean;
    importWorkerCount?: number;
  } = {},
): Promise<{ taskId: string }> {
  if (!desktopRuntime) throw new Error("文件夹导入仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<{ taskId: string }>("start_scan", {
    rootPath,
    includeSubfolders: options.includeSubfolders ?? false,
    includeSubfolderImages: options.includeSubfolderImages ?? true,
    importWorkerCount: options.importWorkerCount,
  });
}

export async function rescanLibrary(
  libraryId: number,
  options: { importWorkerCount?: number } = {},
): Promise<{ taskId: string }> {
  if (!desktopRuntime) throw new Error("重新扫描仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<{ taskId: string }>("rescan_library", {
    libraryId,
    importWorkerCount: options.importWorkerCount,
  });
}

export async function cancelLibraryScan(
  taskId: string,
): Promise<{ taskId: string; accepted: boolean }> {
  if (!desktopRuntime) return { taskId, accepted: false };
  return invoke<{ taskId: string; accepted: boolean }>("cancel_scan", { taskId });
}

export async function fetchThumbnail(assetId: number): Promise<string> {
  const visual = await getVisualFixture();
  if (visual) return visual.tools.fixtureThumbnail(assetId);
  if (!desktopRuntime) throw new Error(`桌面缩略图 ${assetId} 在浏览器预览中不可用。`);
  return invoke<string>("get_thumbnail_data_url", { assetId });
}

export async function fetchPreview(
  assetId: number,
  tier: "screen" | "original" = "screen",
  maxWidth = 1920,
  maxHeight = 1200,
): Promise<string> {
  if (!desktopRuntime) return fetchThumbnail(assetId);
  return invoke<string>("get_preview_data_url", {
    assetId,
    tier,
    maxWidth,
    maxHeight,
  });
}

export async function removeLibrary(libraryId: number): Promise<boolean> {
  if (!desktopRuntime) return false;
  return invoke<boolean>("remove_library", { libraryId });
}

export async function relinkLibrary(
  libraryId: number,
  sourcePath: string,
  expectedSourcePath: string,
  onProgress: (progress: LibraryRelinkProgress) => void,
): Promise<LibrarySummary> {
  if (!desktopRuntime) throw new Error("更改图库地址仅在 PhotoOrganizer 桌面应用中可用。");
  const progress = new Channel<LibraryRelinkProgress>();
  progress.onmessage = onProgress;
  try {
    return await invoke<LibrarySummary>("relink_library", {
      libraryId,
      sourcePath,
      expectedSourcePath,
      progress,
    });
  } finally {
    progress.onmessage = () => {};
  }
}

export async function setLibraryParent(
  libraryId: number,
  parentLibraryId: number | null,
): Promise<boolean> {
  if (!desktopRuntime) return false;
  return invoke<boolean>("set_library_parent", { libraryId, parentLibraryId });
}

export async function assignAssetToLibrary(
  assetId: number,
  targetLibraryId: number,
): Promise<boolean> {
  if (!desktopRuntime) return false;
  return invoke<boolean>("assign_asset_to_library", { assetId, targetLibraryId });
}

export async function openLibraryInExplorer(libraryId: number): Promise<void> {
  if (!desktopRuntime) return;
  await invoke("open_library_in_explorer", { libraryId });
}

export async function fetchSemanticStatus(): Promise<SemanticRuntimeStatus> {
  const visual = await getVisualFixture();
  if (visual) return visual.fixture.semanticStatus;
  if (!desktopRuntime) {
    return {
      status: "model_unavailable",
      message: "浏览器预览不加载本地模型。",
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
    };
  }
  return invoke<SemanticRuntimeStatus>("get_semantic_status");
}

export async function fetchGpuCapabilities(): Promise<GpuCapabilities> {
  if (!desktopRuntime) {
    return {
      status: "unsupported_platform",
      message: "浏览器预览不检测本地 GPU；分析使用 CPU。",
      adapters: [],
      selectedAdapterIndex: null,
      dedicatedGpuAvailable: false,
      recommendedAnalysisBatchSize: 8,
      highCapacityBatchCeiling: 0,
      adapterMemory: null,
      directml: {
        id: "directml",
        state: "not_configured",
        message: "桌面版 DirectML Provider 尚未完成自检，当前分析使用 CPU。",
      },
    };
  }
  return invoke<GpuCapabilities>("get_gpu_capabilities");
}

export async function prepareSemanticModel(
  topicModel = "siglip2-base",
  backend: "cpu" | "direct_ml" = "cpu",
): Promise<SemanticRuntimeStatus> {
  if (!desktopRuntime) throw new Error("模型准备仅在桌面应用中可用。");
  return invoke<SemanticRuntimeStatus>("prepare_semantic_model", { topicModel, backend });
}

function browserSubjectStatus(): SubjectRuntimeStatus {
  const unavailable = {
    name: "none",
    version: "0",
    analysisVersion: "subject-interface-v1",
    license: null,
    installed: false,
    modelSizeBytes: null,
    modelSha256: null,
    supportedBackends: ["cpu"],
  };
  return {
    status: "model_unavailable",
    message: "浏览器预览不加载本地主体模型。",
    model: unavailable,
    faceModel: { ...unavailable, name: "none-face" },
    selectedBackend: null,
  };
}

export async function fetchSubjectStatus(): Promise<SubjectRuntimeStatus> {
  const visual = await getVisualFixture();
  if (visual) return visual.fixture.subjectStatus ?? browserSubjectStatus();
  if (!desktopRuntime) return browserSubjectStatus();
  return invoke<SubjectRuntimeStatus>("get_subject_status");
}

export async function prepareSubjectModel(
  backend: "cpu" | "direct_ml" = "cpu",
): Promise<SubjectRuntimeStatus> {
  if (!desktopRuntime) throw new Error("主体模型准备仅在桌面应用中可用。");
  return invoke<SubjectRuntimeStatus>("prepare_subject_model", { backend });
}

export async function clearSubjectData(): Promise<number> {
  if (!desktopRuntime) return 0;
  return invoke<number>("clear_subject_data");
}

export async function fetchSemanticCatalog(): Promise<SemanticLabelDescriptor[]> {
  const visual = await getVisualFixture();
  if (visual) return visual.fixture.semanticCatalog;
  if (!desktopRuntime) return [];
  return invoke<SemanticLabelDescriptor[]>("get_semantic_catalog");
}

export async function fetchLibraryFolders(libraryId: number): Promise<FolderSummary[]> {
  const visual = await getVisualFixture();
  if (visual) return visual.fixture.folders;
  if (!desktopRuntime) return [];
  return invoke<FolderSummary[]>("list_library_folders", { libraryId });
}

export async function fetchSemanticGroups(libraryId: number): Promise<SemanticGroupSummary[]> {
  const visual = await getVisualFixture();
  if (visual) return visual.fixture.semanticGroups;
  if (!desktopRuntime) return [];
  return invoke<SemanticGroupSummary[]>("list_semantic_groups", { libraryId });
}

export async function fetchSemanticProgress(libraryId: number): Promise<SemanticProgress | null> {
  const visual = await getVisualFixture();
  if (visual) return visual.fixture.semanticProgress;
  if (!desktopRuntime) return null;
  return invoke<SemanticProgress | null>("get_semantic_progress", { libraryId });
}

export async function startSemanticAnalysis(
  libraryId: number,
  force = false,
  options: { batchSize?: number } = {},
): Promise<{ jobId: string }> {
  if (!desktopRuntime) throw new Error("语义分析仅在桌面应用中可用。");
  return invoke<{ jobId: string }>("start_semantic_analysis", {
    libraryId,
    force,
    batchSize: options.batchSize,
  });
}

export async function startSemanticAnalysisForAssets(
  libraryId: number,
  assetIds: number[],
  options: { batchSize?: number } = {},
): Promise<{ jobId: string }> {
  if (!desktopRuntime) throw new Error("语义分析仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<{ jobId: string }>("start_semantic_analysis_selected", {
    libraryId,
    assetIds,
    batchSize: options.batchSize,
  });
}

export async function reanalyzeAsset(
  libraryId: number,
  assetId: number,
  options: { batchSize?: number } = {},
): Promise<{ jobId: string }> {
  if (!desktopRuntime) throw new Error("语义分析仅在桌面应用中可用。");
  return invoke<{ jobId: string }>("reanalyze_asset", {
    libraryId,
    assetId,
    batchSize: options.batchSize,
  });
}

export async function pauseSemanticAnalysis(jobId: string) {
  if (!desktopRuntime) return { jobId, accepted: false };
  return invoke<{ jobId: string; accepted: boolean }>("pause_semantic_analysis", { jobId });
}

export async function resumeSemanticAnalysis(jobId: string) {
  if (!desktopRuntime) return { jobId, accepted: false };
  return invoke<{ jobId: string; accepted: boolean }>("resume_semantic_analysis", { jobId });
}

export async function cancelSemanticAnalysis(jobId: string) {
  if (!desktopRuntime) return { jobId, accepted: false };
  return invoke<{ jobId: string; accepted: boolean }>("cancel_semantic_analysis", { jobId });
}

export async function subscribeScanProgress(
  onProgress: (progress: ScanProgress) => void,
): Promise<UnlistenFn> {
  const visual = await getVisualFixture();
  if (visual?.fixture.progress) {
    const progress = visual.fixture.progress;
    const timer = window.setTimeout(() => onProgress(progress), 80);
    return () => window.clearTimeout(timer);
  }
  if (!desktopRuntime) return () => undefined;
  return listen<ScanProgress>("scan-progress", (event) => onProgress(event.payload));
}

export async function subscribeSemanticProgress(
  onProgress: (progress: SemanticProgress) => void,
): Promise<UnlistenFn> {
  const visual = await getVisualFixture();
  if (visual?.fixture.semanticProgress) {
    const progress = visual.fixture.semanticProgress;
    const timer = window.setTimeout(() => onProgress(progress), 100);
    return () => window.clearTimeout(timer);
  }
  if (!desktopRuntime) return () => undefined;
  return listen<SemanticProgress>("semantic-progress", (event) => onProgress(event.payload));
}

export async function subscribeSemanticStatus(
  onStatus: (status: SemanticRuntimeStatus) => void,
): Promise<UnlistenFn> {
  if (!desktopRuntime) return () => undefined;
  return listen<SemanticRuntimeStatus>("semantic-status", (event) => onStatus(event.payload));
}

export async function subscribeSubjectStatus(
  onStatus: (status: SubjectRuntimeStatus) => void,
): Promise<UnlistenFn> {
  if (!desktopRuntime) return () => undefined;
  return listen<SubjectRuntimeStatus>("subject-status", (event) => onStatus(event.payload));
}

export async function fetchFavoriteAssetIds(libraryId: number): Promise<number[]> {
  if (!desktopRuntime) return [];
  return invoke<number[]>("list_favorite_asset_ids", { libraryId });
}

export async function fetchFavoriteAssets(libraryId: number): Promise<WorkflowAsset[]> {
  if (!desktopRuntime) return [];
  return invoke<WorkflowAsset[]>("list_favorite_assets", { libraryId });
}

export async function setAssetFavorite(assetId: number, favorite: boolean): Promise<boolean> {
  if (!desktopRuntime) return favorite;
  return invoke<boolean>("set_asset_favorite", { assetId, favorite });
}

export async function fetchCollections(): Promise<CollectionSummary[]> {
  if (!desktopRuntime) return [];
  return invoke<CollectionSummary[]>("list_collections");
}

export async function fetchBrowseNodes(): Promise<BrowseNode[]> {
  if (!desktopRuntime) return [];
  return invoke<BrowseNode[]>("list_browse_nodes");
}

export async function createCollection(
  name: string,
  description = "",
  parentCollectionId: number | null = null,
): Promise<CollectionSummary> {
  if (!desktopRuntime) throw new Error("收藏夹仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<CollectionSummary>("create_collection", {
    name,
    description,
    parentCollectionId,
  });
}

export async function renameCollection(
  collectionId: number,
  name: string,
): Promise<CollectionSummary> {
  if (!desktopRuntime) throw new Error("收藏夹仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<CollectionSummary>("rename_collection", { collectionId, name });
}

export async function moveCollection(
  collectionId: number,
  parentCollectionId: number | null,
): Promise<CollectionSummary> {
  if (!desktopRuntime) throw new Error("收藏夹仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<CollectionSummary>("move_collection", { collectionId, parentCollectionId });
}

export async function deleteCollection(
  collectionId: number,
  mode: CollectionDeleteMode = "deleteSubtree",
): Promise<boolean> {
  if (!desktopRuntime) return false;
  return invoke<boolean>("delete_collection", { collectionId, mode });
}

export async function fetchCollection(collectionId: number): Promise<CollectionDetail> {
  if (!desktopRuntime) throw new Error("收藏夹仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<CollectionDetail>("get_collection", { collectionId });
}

export async function addAssetsToCollection(
  collectionId: number,
  assetIds: number[],
): Promise<CollectionSummary> {
  if (!desktopRuntime) throw new Error("收藏夹仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<CollectionSummary>("add_assets_to_collection", { collectionId, assetIds });
}

export async function addAssetsToCollections(
  collectionIds: number[],
  assetIds: number[],
): Promise<CollectionSummary[]> {
  if (!desktopRuntime) throw new Error("收藏夹仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<CollectionSummary[]>("add_assets_to_collections", {
    collectionIds,
    assetIds,
  });
}

export async function removeAssetsFromCollection(
  collectionId: number,
  assetIds: number[],
): Promise<CollectionSummary> {
  if (!desktopRuntime) throw new Error("收藏夹仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<CollectionSummary>("remove_assets_from_collection", { collectionId, assetIds });
}

export async function moveAssetsBetweenCollections(
  sourceCollectionId: number,
  targetCollectionId: number,
  assetIds: number[],
): Promise<CollectionMembershipMutation> {
  if (!desktopRuntime) throw new Error("收藏夹仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<CollectionMembershipMutation>("move_assets_between_collections", {
    sourceCollectionId,
    targetCollectionId,
    assetIds,
  });
}

export async function fetchDuplicateGroups(
  libraryId: number,
  limit = 100,
): Promise<DuplicateGroup[]> {
  if (!desktopRuntime) return [];
  return invoke<DuplicateGroup[]>("list_duplicate_groups", { libraryId, limit });
}

export async function searchLocalImages(
  libraryId: number,
  query: string,
  options: { limit?: number; minimumSimilarity?: number } = {},
): Promise<LocalSearchResponse> {
  if (!desktopRuntime) {
    return { query, normalizedQuery: query, embeddedAssetCount: 0, items: [] };
  }
  return invoke<LocalSearchResponse>("search_local_images", {
    libraryId,
    query,
    limit: options.limit ?? 80,
    minimumSimilarity: options.minimumSimilarity ?? 0.05,
  });
}

export async function fetchSimilarAssets(
  libraryId: number,
  assetId: number,
  options: { limit?: number; minimumSimilarity?: number } = {},
): Promise<SimilarAsset[]> {
  if (!desktopRuntime) return [];
  return invoke<SimilarAsset[]>("find_similar_assets", {
    libraryId,
    assetId,
    limit: options.limit ?? 80,
    minimumSimilarity: options.minimumSimilarity ?? 0.7,
  });
}

export async function fetchSimilarAssetSearch(
  libraryId: number,
  assetId: number,
  dimension: SimilarityDimension,
  options: { limit?: number } = {},
): Promise<SimilarAssetSearchResponse> {
  const limit = options.limit ?? 80;
  const visual = await getVisualFixture();
  if (visual) {
    const candidates = visual.fixture.assets
      .filter((asset) => asset.libraryId === libraryId && asset.id !== assetId)
      .slice(0, limit)
      .map((asset, index, all): SimilarAsset => ({
        id: asset.id,
        libraryId: asset.libraryId,
        fileName: asset.fileName,
        extension: asset.extension,
        fileSize: asset.fileSize,
        width: asset.width,
        height: asset.height,
        captureTime: asset.captureTime,
        rating: asset.rating,
        colorLabel: asset.colorLabel,
        isFavorite: false,
        thumbnailAvailable: asset.thumbnailAvailable,
        similarity: Math.max(0.62, 0.96 - index / Math.max(all.length, 1) / 2),
      }));
    const candidateCount = visual.fixture.assets.filter(
      (asset) => asset.libraryId === libraryId && asset.id !== assetId,
    ).length;
    return {
      dimension,
      items: candidates,
      candidateCount,
      omittedCount: 0,
      truncated: candidateCount > candidates.length,
    };
  }
  if (!desktopRuntime) {
    return { dimension, items: [], candidateCount: 0, omittedCount: 0, truncated: false };
  }
  return invoke<SimilarAssetSearchResponse>("search_similar_assets", {
    libraryId,
    assetId,
    dimension,
    limit,
  });
}

export async function fetchSimilarityClusters(
  libraryId: number,
  threshold = 0.92,
): Promise<SimilarityClusterResponse> {
  if (!desktopRuntime) {
    return { clusters: [], embeddedAssetCount: 0, candidatePairCount: 0, truncated: false };
  }
  return invoke<SimilarityClusterResponse>("build_similarity_clusters", {
    libraryId,
    threshold,
  });
}

export async function fetchFaceFeatureStatus(): Promise<FaceFeatureStatus> {
  if (!desktopRuntime) {
    return {
      status: "model_unavailable",
      message: "浏览器预览不加载本地人脸模型。",
      enabled: false,
      modelInstalled: false,
      detectionCount: 0,
      clusterCount: 0,
      privacyNote: "人脸派生数据只保存在本机，并可清空。",
    };
  }
  return invoke<FaceFeatureStatus>("get_face_feature_status");
}

export async function clearFaceData(): Promise<FaceFeatureStatus> {
  if (!desktopRuntime) return fetchFaceFeatureStatus();
  return invoke<FaceFeatureStatus>("clear_face_data");
}

export async function renderEditPreview(
  assetId: number,
  recipe: EditRecipe,
  maxWidth = 1920,
  maxHeight = 1200,
): Promise<string> {
  if (!desktopRuntime) return fetchThumbnail(assetId);
  return invoke<string>("render_edit_preview", { assetId, recipe, maxWidth, maxHeight });
}

export async function chooseEditedCopyTarget(fileName: string): Promise<string | null> {
  if (!desktopRuntime) return null;
  const extension = fileName.split(".").pop()?.toLowerCase();
  const supported = extension && ["jpg", "jpeg", "png", "webp"].includes(extension);
  const base = supported ? fileName.slice(0, -(extension.length + 1)) : fileName;
  const outputPath = await save({
    title: "另存编辑副本（不会覆盖已有文件）",
    defaultPath: `${base}-edited.${supported ? extension : "jpg"}`,
    filters: [
      { name: "JPEG", extensions: ["jpg", "jpeg"] },
      { name: "PNG", extensions: ["png"] },
      { name: "WebP", extensions: ["webp"] },
    ],
  });
  return typeof outputPath === "string" ? outputPath : null;
}

export async function previewEditExport(
  assetId: number,
  targetPath: string,
  recipe: EditRecipe,
): Promise<EditExportPlan> {
  if (!desktopRuntime) throw new Error("编辑导出仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<EditExportPlan>("preview_edit_export", { assetId, targetPath, recipe });
}

export async function executeEditExport(planId: string): Promise<EditExportResult> {
  if (!desktopRuntime) throw new Error("编辑导出仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<EditExportResult>("execute_edit_export", { planId });
}

export async function previewEditRollback(planId: string): Promise<EditRollbackPlan> {
  if (!desktopRuntime) throw new Error("编辑副本回滚仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<EditRollbackPlan>("preview_edit_rollback", { planId });
}

export async function executeEditRollback(planId: string): Promise<EditExportResult> {
  if (!desktopRuntime) throw new Error("编辑副本回滚仅在 PhotoOrganizer 桌面应用中可用。");
  return invoke<EditExportResult>("execute_edit_rollback", { planId });
}
