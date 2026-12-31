import { emptyCaptureMetadataFilter, emptyEffectiveClassification } from "../types";
import { assetQueryFromV1, createAssetQueryV1 } from "../query";
import { captureMetadataValueLabel } from "../captureMetadata";
import { captureCameraLabel, selectedColorMetric } from "../assetCardContext";
import { canonicalSubjectFilterValue, subjectFilterOptions } from "../classificationLabels";
import type {
  AssetQuery,
  AssetListItem,
  AssetFilter,
  AssetPage,
  CaptureMetadataField,
  CaptureMetadataOption,
  FolderSummary,
  LibrarySummary,
  CopyPlanIssue,
  CopyExportNameSegment,
  OrganizationPlanItemV2,
  OrganizationPlanSummaryV2,
  OrganizationPlanV2,
  OrganizationPlanScopeV2,
  ScanProgress,
  SemanticGroupSummary,
  SemanticLabelDescriptor,
  SemanticProgress,
  SemanticRuntimeStatus,
  SortColor,
  SortDirection,
  SortField,
} from "../types";

export type VisualFixtureScenario =
  "library" | "scanning" | "error" | "organization" | "large-library";

export interface VisualFixture {
  scenario: VisualFixtureScenario;
  libraries: LibrarySummary[];
  assets: AssetListItem[];
  progress: ScanProgress | null;
  semanticProgress: SemanticProgress | null;
  semanticStatus: SemanticRuntimeStatus;
  subjectStatus?: import("../types").SubjectRuntimeStatus;
  semanticCatalog: SemanticLabelDescriptor[];
  semanticGroups: SemanticGroupSummary[];
  folders: FolderSummary[];
  startupError: string | null;
}

const rootPath = "C:\\test-data\\专业界面验收图库";

const semanticCatalog: SemanticLabelDescriptor[] = [
  ["photo_portrait", "人像"],
  ["photo_landscape", "风光"],
  ["photo_wildlife", "动物"],
  ["photo_still_life", "静物特写"],
  ["photo_other", "其他（含抽象）"],
  ["indoor", "室内"],
  ["outdoor", "室外"],
  ["single_person", "单人"],
  ["multiple_people", "多人"],
  ["animal", "动物"],
  ["vehicle", "车辆"],
  ["plant", "植物"],
  ["food", "食物"],
].map(([id, displayName]) => ({
  id,
  displayName,
  categoryGroup: id.startsWith("photo_")
    ? "scene"
    : ["single_person", "multiple_people", "animal", "vehicle", "plant", "food"].includes(id)
      ? "subject"
      : "context",
  threshold: id === "photo_other" ? 0 : id === "single_person" ? 0.45 : 0.16,
  isPrimaryCategory: id.startsWith("photo_"),
  taxonomyVersion:
    id.startsWith("photo_") || id === "indoor" || id === "outdoor"
      ? "photo-organizer-photography-topics-v7"
      : "photo-organizer-subject-tags-v4",
}));

const library: LibrarySummary = {
  id: 9100,
  rootPath,
  name: "专业界面验收图库",
  sourcePath: rootPath,
  sourceIdentityKey: "c:/test-data/专业界面验收图库",
  parentLibraryId: null,
  displayOrder: 0,
  createdAt: "2026-08-01T08:00:00Z",
  lastScanAt: "2026-08-07T02:42:00Z",
  status: "ready",
  assetCount: 18,
  presentCount: 18,
  missingCount: 0,
  semanticPendingCount: 7,
};

const largeLibraryAssetCount = 27_400;
const largeLibraryRootPath = `${rootPath}\\大型合成图库`;
const largeLibrary: LibrarySummary = {
  ...library,
  name: "大型随机访问验收图库",
  rootPath: largeLibraryRootPath,
  sourcePath: largeLibraryRootPath,
  sourceIdentityKey: "c:/test-data/大型合成图库",
  assetCount: largeLibraryAssetCount,
  presentCount: largeLibraryAssetCount,
  missingCount: 0,
  semanticPendingCount: 0,
};

const names = [
  "青岛海岸_晨雾_001.jpg",
  "建筑立面_几何阴影_002.webp",
  "产品静物_蓝色玻璃_003.png",
  "山谷与云层_004.jpg",
  "城市夜景_雨后街道_005.jpg",
  "森林步道_006.webp",
  "白色陶瓷器皿_007.png",
  "海面与防波堤_008.jpg",
  "展厅产品拍摄_超长文件名用于验证省略与布局稳定性_009.jpg",
  "红色建筑细节_010.webp",
  "湖畔薄雾_011.jpg",
  "工作室布光测试_012.png",
  "沙丘纹理_013.jpg",
  "室内空间_014.webp",
  "蓝调时刻_015.jpg",
  "玻璃幕墙_016.png",
  "岩石与海浪_017.jpg",
  "深色产品背景_018.webp",
] as const;

const palettes = [
  ["#94a8b8", "#d6dfe4", "#3e6273", "#d9b27d"],
  ["#64717e", "#c9d0d5", "#303842", "#9fa9b1"],
  ["#426b86", "#b8d0dc", "#244254", "#d8e2e7"],
  ["#81919c", "#d9d9d2", "#465860", "#b39a78"],
  ["#263746", "#657b8b", "#18242e", "#bb785e"],
  ["#516b5b", "#aab8a8", "#263b31", "#d4c6a7"],
] as const;

const assets: AssetListItem[] = names.map((fileName, index) => {
  const palette = palettes[index % palettes.length];
  const extension = fileName.split(".").at(-1) ?? "jpg";
  const labels = semanticLabelsFor(index);
  const toneLabel = index % 3 === 0 ? "low_key" : index % 3 === 1 ? "balanced" : "high_key";
  const saturationLabel = index % 3 === 0 ? "low" : index % 3 === 1 ? "medium" : "high";
  const dominantColorCategory = ["blue", "gray", "cyan", "orange"][index % 4];
  return {
    id: 9200 + index,
    libraryId: library.id,
    absolutePath: `${rootPath}\\${fileName}`,
    relativePath: fileName,
    fileName,
    extension,
    fileSize: 1_800_000 + index * 183_271,
    modifiedAt: Date.parse(
      `2026-08-${String((index % 6) + 1).padStart(2, "0")}T${String(8 + (index % 10)).padStart(2, "0")}:24:00Z`,
    ),
    width: index % 3 === 0 ? 4032 : 3000,
    height: index % 3 === 0 ? 3024 : 2250,
    orientation: 1,
    captureTime: `2026-08-${String((index % 6) + 1).padStart(2, "0")}T${String(6 + (index % 12)).padStart(2, "0")}:18:00`,
    cameraMake: index % 2 === 0 ? "FUJIFILM" : "SONY",
    cameraModel: index % 2 === 0 ? "X-T5" : "ILCE-7M4",
    lensModel: index % 2 === 0 ? "XF16-55mmF2.8" : "FE 35mm F1.4 GM",
    exposureTime: index % 4 === 0 ? "1/125" : "1/250",
    aperture: index % 3 === 0 ? 2.8 : 5.6,
    iso: index % 5 === 0 ? 800 : 200,
    focalLength: index % 2 === 0 ? 35 : 50,
    fileStatus: "present",
    scanStatus: "indexed",
    analysisStatus: "completed",
    errorMessage: null,
    thumbnailAvailable: true,
    brightness: 0.28 + ((index * 7) % 58) / 100,
    contrast: 0.31 + ((index * 5) % 43) / 100,
    toneLabel,
    saturation: 0.22 + ((index * 9) % 54) / 100,
    chroma: 0.18 + ((index * 11) % 58) / 100,
    saturationLabel,
    dominantColor: palette[index % palette.length],
    dominantColorCategory,
    colorPalette: null,
    neutralRatio: 0.18,
    dominantColorCoverage: 0.52,
    semanticStatus: "completed",
    semanticError: null,
    semanticAnalyzedAt: "2026-08-07T03:12:00Z",
    rating: index === 0 ? 4 : index === 5 ? 2 : 0,
    colorLabel: index === 0 ? "red" : index === 4 ? "blue" : null,
    semanticLabels: labels,
    classification: fixtureClassification(
      labels,
      toneLabel,
      dominantColorCategory,
      saturationLabel,
    ),
  };
});

function createLargeLibraryAssets(): AssetListItem[] {
  return Array.from({ length: largeLibraryAssetCount }, (_, index) => {
    const template = assets[index % assets.length]!;
    const sequence = index + 1;
    const fileName = `Fixture-${String(sequence).padStart(5, "0")}.jpg`;
    const captureTime = new Date(Date.UTC(2026, 0, 1) + index * 60_000).toISOString();

    return {
      ...template,
      id: 100_000 + index,
      libraryId: largeLibrary.id,
      absolutePath: `${largeLibraryRootPath}\\${fileName}`,
      relativePath: fileName,
      fileName,
      extension: "jpg",
      fileSize: 2_000_000 + index * 173,
      modifiedAt: Date.parse(captureTime),
      captureTime,
    };
  });
}

export function visualCopyExportPlanFixture(): OrganizationPlanV2 {
  const scope: OrganizationPlanScopeV2 = {
    kind: "query",
    query: assetQueryFromV1(createAssetQueryV1(null)),
  };
  const rules = {
    version: "copy-export-rules-v2" as const,
    layout: "preserve_original" as const,
    conflictPolicy: "block" as const,
    missingCaptureTimePolicy: "filename_then_unknown_folder" as const,
    markUnknownTimeInFlat: true,
    fileName: {
      enabled: false,
      segments: ["capture_date", "capture_time", "original_stem"] as CopyExportNameSegment[],
      dateFormat: "yyyy-MM-dd",
      timeFormat: "HH-mm-ss",
      separator: "_",
      prefix: "",
      suffix: "",
      invalidCharPolicy: "block" as const,
    },
  };
  const targetRoot = "D:/示例导出/2026 夏日行程/海岸与建筑最终交付";
  const existingTargetIssue: CopyPlanIssue = {
    code: "target_exists",
    detail: "目标文件夹已存在；复制计划只允许创建全新的目录。",
    assetId: null,
    sourcePath: null,
    targetPath: targetRoot,
  };
  const summary: OrganizationPlanSummaryV2 = {
    planId: "visual-copy-plan",
    revision: "visual-copy-revision",
    status: "blocked",
    scope,
    targetRoot,
    matchedCount: 12,
    eligibleCount: 0,
    skippedCount: 0,
    blockedCount: 2,
    estimatedBytes: 18_642_330,
    issues: [existingTargetIssue],
    snapshotBlake3: "visual-copy-snapshot",
    createdAt: "2026-10-23T03:30:00Z",
    rules,
    filenameTimeCount: 0,
    modifiedTimeCount: 0,
    unknownTimeCount: 0,
    tree: {
      name: "海岸与建筑最终交付",
      relativePath: "",
      fileCount: 10,
      byteCount: 18_642_330,
      children: [
        {
          name: "巴塞罗那海岸线与现代建筑_晨间光影长目录名称校验",
          relativePath: "巴塞罗那海岸线与现代建筑_晨间光影长目录名称校验",
          fileCount: 6,
          byteCount: 10_224_118,
          children: [
            {
              name: "最终交付版本 02 – café 与 финальная подборка",
              relativePath:
                "巴塞罗那海岸线与现代建筑_晨间光影长目录名称校验/最终交付版本 02 – café 与 финальная подборка",
              fileCount: 3,
              byteCount: 5_418_212,
              children: [],
            },
          ],
        },
        {
          name: "室内空间与展览记录",
          relativePath: "室内空间与展览记录",
          fileCount: 4,
          byteCount: 7_911_060,
          children: [],
        },
      ],
    },
  };
  const items: OrganizationPlanItemV2[] = [
    {
      ordinal: 1,
      assetId: 9200,
      libraryId: library.id,
      sourceRootPath: `${rootPath}/本地采集与精选原片`,
      sourcePath: `${rootPath}/巴塞罗那海岸线与现代建筑_晨间光影长目录名称校验/青岛海岸_晨雾_001.jpg`,
      sourceRelativePath: "巴塞罗那海岸线与现代建筑_晨间光影长目录名称校验/青岛海岸_晨雾_001.jpg",
      sourceFingerprintBlake3: "visual-source-hash-1",
      sourceSize: 4_681_440,
      sourceModifiedAt: 1_760_000_000,
      captureTime: "2026-08-01T06:18:00",
      classificationRevision: 3,
      targetRelativePath: "巴塞罗那海岸线与现代建筑_晨间光影长目录名称校验/青岛海岸_晨雾_001.jpg",
      targetPath: `${targetRoot}/巴塞罗那海岸线与现代建筑_晨间光影长目录名称校验/青岛海岸_晨雾_001.jpg`,
      status: "blocked",
      issues: [existingTargetIssue],
      timeSource: "exif",
      effectiveTime: "2026-08-01T06:18:00",
      targetFileName: "青岛海岸_晨雾_001.jpg",
      cameraModel: "X-T5",
      lensModel: "XF 23mm F1.4",
      rating: 4,
      category: "landscape",
    },
    {
      ordinal: 2,
      assetId: 9201,
      libraryId: library.id,
      sourceRootPath: `${rootPath}/本地采集与精选原片`,
      sourcePath: `${rootPath}/室内空间与展览记录/建筑立面_几何阴影_002.webp`,
      sourceRelativePath: "室内空间与展览记录/建筑立面_几何阴影_002.webp",
      sourceFingerprintBlake3: "visual-source-hash-2",
      sourceSize: 3_214_880,
      sourceModifiedAt: 1_760_000_001,
      captureTime: "2026-08-02T07:18:00",
      classificationRevision: 3,
      targetRelativePath: "室内空间与展览记录/建筑立面_几何阴影_002.webp",
      targetPath: `${targetRoot}/室内空间与展览记录/建筑立面_几何阴影_002.webp`,
      status: "blocked",
      issues: [existingTargetIssue],
      timeSource: "exif",
      effectiveTime: "2026-08-02T07:18:00",
      targetFileName: "建筑立面_几何阴影_002.webp",
      cameraModel: "X-T5",
      lensModel: null,
      rating: null,
      category: null,
    },
  ];
  return { summary, items, itemTotal: 10, itemPage: 1, itemPageSize: 100 };
}

export function visualFixtureFromSearch(search: string): VisualFixture | null {
  const value = new URLSearchParams(search).get("visual-fixture");
  if (!isScenario(value)) return null;
  const fixtureLibrary = value === "large-library" ? largeLibrary : library;
  const fixtureAssets =
    value === "error" ? [] : value === "large-library" ? createLargeLibraryAssets() : assets;
  const semanticGroupAssets = value === "large-library" ? fixtureAssets : assets;

  return {
    scenario: value,
    libraries: value === "error" ? [] : [fixtureLibrary],
    assets: fixtureAssets,
    progress:
      value === "scanning"
        ? {
            taskId: "visual-fixture-scan",
            libraryId: library.id,
            status: "running",
            stage: "processing",
            discovered: 124,
            processed: 74,
            succeeded: 71,
            failed: 1,
            skipped: 2,
            missing: 0,
            currentPath: `${rootPath}\\待处理\\建筑立面_075.jpg`,
            error: null,
          }
        : null,
    semanticProgress:
      value === "scanning"
        ? {
            jobId: "visual-semantic-job",
            libraryId: library.id,
            status: "running",
            total: 18,
            processed: 11,
            completed: 11,
            failed: 0,
            skipped: 0,
            currentAssetId: 9211,
            currentPath: `${rootPath}\\工作室布光测试_012.png`,
            executionBackend: "cpu",
            modelName: "Places365-ResNet18",
            modelVersion: "onnx-2026-08-10",
            error: null,
          }
        : null,
    semanticStatus: {
      status: "ready",
      message:
        "Places365 ResNet-18 已就绪；环境证据与摄影题材候选已启用 SigLIP2-Base-Patch16-224。",
      model: {
        name: "Places365-ResNet18",
        version: "onnx-2026-08-10",
        analysisVersion: "photo-organizer-semantic-places365-photography-v1",
        license: "MIT",
        installed: true,
        modelSizeBytes: 45_575_731,
        modelSha256: "3c3cd0d42693e2957fcaa0bc365ce78e169a2e1162356742adfbd11077e8f7bf",
        supportedBackends: ["cpu"],
      },
      topicModel: {
        name: "SigLIP2-Base-Patch16-224",
        version: "onnx-int8-2026-08-11",
        analysisVersion: "photo-organizer-semantic-topic-candidates-siglip2-v7",
        license: "Apache-2.0",
        installed: true,
        modelSizeBytes: 378_000_135,
        modelSha256: "bfe28fe2ccdb685874586648035ea349593e487ce33bd0939b28813681a8f167",
        supportedBackends: ["cpu"],
      },
      selectedBackend: "cpu",
    },
    subjectStatus: {
      status: "ready",
      message: "PicoDet 主体检测与 YuNet 人像辅助模型均已就绪。",
      model: {
        name: "PicoDet-S-COCO",
        version: "onnx-2026-08-10",
        analysisVersion: "photo-organizer-subject-picodet-yunet-v2",
        license: "Apache-2.0",
        installed: true,
        modelSizeBytes: 4_792_914,
        modelSha256: "09fc88131be8ad224f13739a5cf8fc838600d76a77539af7f0400fa90506c5f3",
        supportedBackends: ["cpu"],
      },
      faceModel: {
        name: "YuNet-FaceDetector",
        version: "onnx-2023mar",
        analysisVersion: "photo-organizer-subject-picodet-yunet-v2",
        license: "MIT",
        installed: true,
        modelSizeBytes: 232_589,
        modelSha256: "8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4",
        supportedBackends: ["cpu"],
      },
      selectedBackend: "cpu",
    },
    semanticCatalog,
    semanticGroups: [
      ...[
        ["photo_portrait", "人像"],
        ["photo_landscape", "风光"],
        ["photo_wildlife", "动物"],
        ["photo_still_life", "静物特写"],
        ["photo_other", "其他（含抽象）"],
      ].map(([labelId, displayName]) => ({
        labelId,
        displayName,
        categoryGroup: "scene",
        assetCount: semanticGroupAssets.filter(
          (asset) => asset.classification.primaryCategory.effective === labelId,
        ).length,
      })),
      {
        labelId: "outdoor",
        displayName: "室外",
        categoryGroup: "context",
        assetCount: semanticGroupAssets.filter((asset) =>
          asset.semanticLabels.some((label) => label.labelId === "outdoor"),
        ).length,
      },
    ],
    folders:
      value === "large-library"
        ? [{ relativePath: "", assetCount: largeLibraryAssetCount }]
        : [
            { relativePath: "", assetCount: 18 },
            { relativePath: "精选", assetCount: 8 },
            { relativePath: "待交付", assetCount: 6 },
          ],
    startupError: value === "error" ? "测试夹具：无法打开本地索引，请检查应用日志。" : null,
  };
}

export function fixtureAssetPage(
  fixture: VisualFixture,
  options: {
    sort: SortField;
    direction: SortDirection;
    page: number;
    pageSize: number;
    filter: AssetFilter;
    sortColor?: SortColor;
  },
): AssetPage {
  const filtered = fixture.assets.filter((asset) => matchesFilter(asset, options.filter));
  const sorted = [...filtered].sort((left, right) => {
    return compareAsset(left, right, options.sort, options.direction, options.sortColor ?? "red");
  });
  const offset = (options.page - 1) * options.pageSize;
  return {
    items: sorted.slice(offset, offset + options.pageSize),
    total: sorted.length,
    page: options.page,
    pageSize: options.pageSize,
  };
}

function fixtureMatchingAssets(fixture: VisualFixture, query: AssetQuery): AssetListItem[] {
  if (query.root.kind === "source" && query.root.libraryId !== library.id) return [];
  const filter = {
    ...query.filter,
    favoriteOnly: query.root.kind === "favorites",
    collectionId: query.root.kind === "collection" ? query.root.collectionId : null,
  };
  return fixture.assets.filter((asset) => matchesFilter(asset, filter));
}

export function fixtureMatchingAssetIds(fixture: VisualFixture, query: AssetQuery): number[] {
  return fixtureMatchingAssets(fixture, query).map((asset) => asset.id);
}

const fixtureSubjectOptions = subjectFilterOptions([]);
const fixtureValidSubjectIds = new Set(fixtureSubjectOptions.map((option) => option.value));

function fixtureSubjectIds(asset: AssetListItem): Set<string> {
  const labels = new Set(
    asset.classification.auxiliaryTags.effective
      .map(canonicalSubjectFilterValue)
      .filter((id) => fixtureValidSubjectIds.has(id)),
  );
  if (!labels.size && asset.semanticStatus === "completed") labels.add("subject_unknown");
  return labels;
}

export function fixtureSubjectCounts(
  fixture: VisualFixture,
  query: AssetQuery,
): SemanticGroupSummary[] {
  const scoped = {
    ...query,
    filter: {
      ...query.filter,
      auxiliaryTags: [],
      excludedAuxiliaryTags: [],
      semanticMatch: "any" as const,
    },
  };
  const assets = fixtureMatchingAssets(fixture, scoped);
  const options = subjectFilterOptions(fixture.semanticCatalog);
  const counts = new Map<string, number>();
  for (const asset of assets) {
    const labels = fixtureSubjectIds(asset);
    for (const label of labels) counts.set(label, (counts.get(label) ?? 0) + 1);
  }
  return options.map(({ value, label }) => ({
    labelId: value,
    displayName: label,
    categoryGroup: "subject",
    assetCount: counts.get(value) ?? 0,
  }));
}

export function fixtureAssetNeighbor(
  fixture: VisualFixture,
  query: AssetQuery,
  assetId: number,
  direction: "next" | "previous",
): AssetListItem | null {
  if (query.root.kind === "source" && query.root.libraryId !== library.id) return null;

  const filter: AssetFilter = {
    ...query.filter,
    favoriteOnly: query.root.kind === "favorites",
    collectionId: query.root.kind === "collection" ? query.root.collectionId : null,
  };
  const sorted = fixture.assets
    .filter((asset) => matchesFilter(asset, filter))
    .sort((left, right) => {
      return compareAsset(left, right, query.sort, query.direction, query.sortColor ?? "red");
    });
  const index = sorted.findIndex((asset) => asset.id === assetId);
  if (index < 0) return null;
  return sorted[index + (direction === "next" ? 1 : -1)] ?? null;
}

export function fixtureCaptureMetadataOptions(
  fixture: VisualFixture,
  query: AssetQuery,
  field: CaptureMetadataField,
): CaptureMetadataOption[] {
  if (query.root.kind === "source" && query.root.libraryId !== library.id) return [];

  const filter: AssetFilter = {
    ...query.filter,
    favoriteOnly: query.root.kind === "favorites",
    collectionId: query.root.kind === "collection" ? query.root.collectionId : null,
    captureMetadata: { ...emptyCaptureMetadataFilter(), ...query.filter.captureMetadata },
  };
  filter.captureMetadata![field] = [];

  const counts = new Map<string, number>();
  for (const asset of fixture.assets) {
    if (!matchesFilter(asset, filter)) continue;
    const value = fixtureCaptureMetadataValue(asset, field);
    if (value !== null) counts.set(value, (counts.get(value) ?? 0) + 1);
  }

  return [...counts.entries()]
    .map(([value, assetCount]) => ({
      value,
      label: captureMetadataValueLabel(field, value),
      assetCount,
    }))
    .sort((left, right) => {
      if (field === "camera" || field === "lens") {
        return left.label.localeCompare(right.label, "zh-CN");
      }
      return Number(left.value) - Number(right.value);
    });
}

function fixtureCaptureMetadataValue(
  asset: AssetListItem,
  field: CaptureMetadataField,
): string | null {
  switch (field) {
    case "camera":
      return captureCameraLabel(asset.cameraMake, asset.cameraModel);
    case "lens":
      return asset.lensModel?.trim().replace(/\s+/g, " ") || null;
    case "focalLength":
      return asset.focalLength === null ? null : String(Number(asset.focalLength.toFixed(6)));
    case "shutter": {
      const raw = asset.exposureTime?.trim().replace(/\s*(?:s|sec|secs|second|seconds)\.?$/i, "");
      if (!raw) return null;
      const fraction = raw.match(/^(\d+(?:\.\d+)?)\s*\/\s*(\d+(?:\.\d+)?)$/);
      const seconds = fraction ? Number(fraction[1]) / Number(fraction[2]) : Number(raw);
      return Number.isFinite(seconds) && seconds > 0 ? String(Number(seconds.toFixed(9))) : null;
    }
    case "aperture":
      return asset.aperture === null ? null : String(Number(asset.aperture.toFixed(3)));
    case "iso":
      return asset.iso !== null && asset.iso > 0 ? String(Math.round(asset.iso)) : null;
  }
}

function semanticLabelsFor(index: number) {
  const ids: ReadonlyArray<readonly [string, string]> = [
    ["photo_portrait", "人像"],
    ["photo_landscape", "风光"],
    ["photo_architecture", "建筑"],
    ["photo_still_life", "静物特写"],
    ["photo_wildlife", "动物"],
    ["photo_macro", "植物"],
    ["photo_abstract", "抽象艺术"],
  ];
  const primary = ids[index % ids.length];
  const secondary = index % 4 === 0 ? (["outdoor", "室外"] as const) : null;
  return [primary, secondary]
    .filter((label): label is readonly [string, string] => label !== null)
    .map(([labelId, displayName], rank) => ({
      labelId,
      displayName,
      similarity: 0.29 - rank * 0.04,
      threshold: 0.16,
      modelName: "SigLIP2-Base-Patch16-224",
      modelVersion: "onnx-int8-2026-08-11",
      analysisVersion: isRetiredTopic(labelId)
        ? "photo-organizer-semantic-topic-candidates-siglip2-v6"
        : "photo-organizer-semantic-topic-candidates-siglip2-v7",
      taxonomyVersion: isRetiredTopic(labelId)
        ? "photo-organizer-photography-topics-v6"
        : "photo-organizer-photography-topics-v7",
      analyzedAt: "2026-08-07T03:12:00Z",
      isManual: false,
      isPrimary: rank === 0,
      categoryGroup: labelId.startsWith("photo_") ? "scene" : "context",
    }));
}

function fixtureClassification(
  labels: ReturnType<typeof semanticLabelsFor>,
  tone: string,
  color: string,
  saturation: string,
) {
  const result = emptyEffectiveClassification();
  const rawPrimary = labels.find((label) => label.isPrimary)?.labelId ?? null;
  const primary = rawPrimary ? (isActiveTopic(rawPrimary) ? rawPrimary : "photo_other") : null;
  const auxiliary = labels.filter((label) => !label.isPrimary).map((label) => label.labelId);
  result.primaryCategory = {
    auto: primary,
    manual: null,
    effective: primary,
    source: primary ? "auto" : "none",
  };
  result.auxiliaryTags = {
    auto: auxiliary,
    manualAdditions: [],
    manualRemovals: [],
    effective: auxiliary,
    source: auxiliary.length ? "auto" : "none",
  };
  result.tone = { auto: tone, manual: null, effective: tone, source: "auto" };
  result.dominantColorCategories = {
    auto: [color],
    manual: null,
    effective: [color],
    source: "auto",
  };
  result.saturationLevel = {
    auto: saturation,
    manual: null,
    effective: saturation,
    source: "auto",
  };
  return result;
}

function isActiveTopic(labelId: string): boolean {
  return ["photo_portrait", "photo_landscape", "photo_wildlife", "photo_still_life"].includes(
    labelId,
  );
}

function isRetiredTopic(labelId: string): boolean {
  return [
    "photo_street",
    "photo_vehicle",
    "photo_architecture",
    "photo_macro",
    "photo_abstract",
  ].includes(labelId);
}

function matchesFilter(asset: AssetListItem, filter: AssetFilter) {
  // The browser fixture has no mutable favorite/collection store. Treat the
  // highest-rated fixture item as a stable favorite so source navigation can
  // still be exercised without inventing a second mutable data store.
  if (filter.favoriteOnly && asset.rating < 4) return false;
  if (filter.collectionId !== null) return false;
  if (filter.capturedFrom && (asset.captureTime?.slice(0, 10) ?? "") < filter.capturedFrom) {
    return false;
  }
  if (filter.capturedTo && (asset.captureTime?.slice(0, 10) ?? "") > filter.capturedTo) {
    return false;
  }
  for (const field of ["camera", "lens", "focalLength", "shutter", "aperture", "iso"] as const) {
    const selected = filter.captureMetadata?.[field] ?? [];
    if (selected.length === 0) continue;
    const value = fixtureCaptureMetadataValue(asset, field);
    if (value === null || !selected.includes(value)) return false;
  }
  if (filter.search) {
    const search = filter.search.toLocaleLowerCase();
    if (!asset.fileName.toLocaleLowerCase().includes(search)) return false;
  }
  if (filter.analysisStatus && asset.semanticStatus !== filter.analysisStatus) return false;
  const ratingThreshold = filter.ratings.length > 0 ? Math.max(...filter.ratings) : null;
  if (ratingThreshold !== null) {
    const comparison = filter.ratingComparison ?? "gte";
    if (
      comparison === "eq"
        ? asset.rating !== ratingThreshold
        : comparison === "lte"
          ? asset.rating > ratingThreshold
          : asset.rating < ratingThreshold
    )
      return false;
  }
  if (filter.unlabeledOnly && asset.colorLabel !== null) return false;
  if (filter.colorLabels.length > 0) {
    if (!asset.colorLabel || !filter.colorLabels.includes(asset.colorLabel)) return false;
  }
  if (
    filter.orientations?.length ||
    filter.aspectRatios?.length ||
    filter.minLongEdge != null ||
    filter.maxLongEdge != null
  ) {
    if (!asset.width || !asset.height || asset.width <= 0 || asset.height <= 0) return false;
    const orientation =
      asset.width === asset.height
        ? "square"
        : asset.width > asset.height
          ? "landscape"
          : "portrait";
    if (filter.orientations?.length && !filter.orientations.includes(orientation)) return false;
    const longEdge = Math.max(asset.width, asset.height);
    const ratio = longEdge / Math.min(asset.width, asset.height);
    if (
      filter.aspectRatios?.length &&
      !filter.aspectRatios.some((value) => {
        const [a, b] = value.split(":").map(Number);
        const target = Math.max(a, b) / Math.min(a, b);
        return Number.isFinite(target) && Math.abs(ratio - target) / target <= 0.01;
      })
    )
      return false;
    if (filter.minLongEdge != null && longEdge < filter.minLongEdge) return false;
    if (filter.maxLongEdge != null && longEdge > filter.maxLongEdge) return false;
  }
  if (filter.formats?.length) {
    const format = asset.extension.toLowerCase() === "jpeg" ? "jpg" : asset.extension.toLowerCase();
    if (!filter.formats.some((value) => value === format)) return false;
  }
  if (filter.capturedTimeFrom || filter.capturedTimeTo) {
    const match = asset.captureTime?.match(/[T ]([01]\d|2[0-3]):([0-5]\d)/);
    if (!match) return false;
    const time = `${match[1]}:${match[2]}`;
    const from = filter.capturedTimeFrom ?? "00:00";
    const to = filter.capturedTimeTo ?? "23:59";
    if (from <= to ? time < from || time > to : time < from && time > to) return false;
  }
  // The fixture has no collection membership store, so an excluded collection is empty.
  if (filter.primaryCategories.length > 0) {
    if (!filter.primaryCategories.includes(asset.classification.primaryCategory.effective ?? "")) {
      return false;
    }
  }
  if (filter.auxiliaryTags.length > 0) {
    const actual = fixtureSubjectIds(asset);
    const matches = filter.auxiliaryTags.map((label) =>
      actual.has(canonicalSubjectFilterValue(label)),
    );
    if (filter.semanticMatch === "all" ? !matches.every(Boolean) : !matches.some(Boolean)) {
      return false;
    }
  }
  if (filter.excludedAuxiliaryTags?.length) {
    const actual = fixtureSubjectIds(asset);
    if (
      filter.excludedAuxiliaryTags.some((label) => actual.has(canonicalSubjectFilterValue(label)))
    )
      return false;
  }
  if (filter.toneLabels.length > 0 && !filter.toneLabels.includes(asset.toneLabel ?? "")) {
    return false;
  }
  if (
    filter.colorCategories.length > 0 &&
    !(asset.classification.dominantColorCategories.effective ?? []).some((value) =>
      filter.colorCategories.includes(value),
    )
  ) {
    return false;
  }
  if (
    filter.saturationLevels.length > 0 &&
    !filter.saturationLevels.includes(asset.classification.saturationLevel.effective ?? "")
  ) {
    return false;
  }
  if (filter.brightnessMin !== null && (asset.brightness ?? -1) < filter.brightnessMin)
    return false;
  if (filter.brightnessMax !== null && (asset.brightness ?? 2) > filter.brightnessMax) return false;
  if (filter.saturationMin !== null && (asset.saturation ?? -1) < filter.saturationMin)
    return false;
  if (filter.saturationMax !== null && (asset.saturation ?? 2) > filter.saturationMax) return false;
  return true;
}

export function fixtureThumbnail(assetId: number): string {
  const index = Math.max(0, assetId - 9200);
  const palette = palettes[index % palettes.length];
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="640" height="480" viewBox="0 0 640 480">
    <rect width="640" height="480" fill="${palette[0]}"/>
    <rect y="300" width="640" height="180" fill="${palette[2]}"/>
    <circle cx="${110 + (index % 4) * 120}" cy="${96 + (index % 3) * 34}" r="58" fill="${palette[3]}" opacity="0.88"/>
    <path d="M0 340 L150 ${170 + (index % 5) * 18} L268 310 L410 ${150 + (index % 4) * 25} L640 330 V480 H0 Z" fill="${palette[1]}" opacity="0.92"/>
    <path d="M0 390 L190 250 L322 360 L500 230 L640 350 V480 H0 Z" fill="${palette[2]}" opacity="0.78"/>
  </svg>`;
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

function isScenario(value: string | null): value is VisualFixtureScenario {
  return (
    value === "library" ||
    value === "scanning" ||
    value === "error" ||
    value === "organization" ||
    value === "large-library"
  );
}

type FixtureSortValue = string | number | null;

function compareAsset(
  left: AssetListItem,
  right: AssetListItem,
  sort: SortField,
  direction: SortDirection,
  sortColor: SortColor,
): number {
  const leftValue = fixtureSortValue(left, sort, sortColor);
  const rightValue = fixtureSortValue(right, sort, sortColor);
  if (leftValue === null && rightValue !== null) return 1;
  if (leftValue !== null && rightValue === null) return -1;

  let comparison = 0;
  if (typeof leftValue === "number" && typeof rightValue === "number") {
    comparison = leftValue - rightValue;
  } else if (typeof leftValue === "string" && typeof rightValue === "string") {
    comparison = leftValue.localeCompare(rightValue, "zh-CN");
  }
  if (comparison !== 0) return direction === "asc" ? comparison : -comparison;
  return left.fileName.localeCompare(right.fileName, "zh-CN") || left.id - right.id;
}

function fixtureSortValue(
  asset: AssetListItem,
  sort: SortField,
  sortColor: SortColor,
): FixtureSortValue {
  switch (sort) {
    case "capture_time":
      return asset.captureTime?.trim() || null;
    case "file_name":
      return asset.fileName;
    case "modified_time":
      return Number.isFinite(asset.modifiedAt) ? asset.modifiedAt : null;
    case "focal_length":
      return positiveFinite(asset.focalLength);
    case "aperture":
      return positiveFinite(asset.aperture);
    case "iso":
      return positiveFinite(asset.iso);
    case "saturation":
      return finiteNumber(asset.saturation);
    case "contrast":
      return finiteNumber(asset.contrast);
    case "brightness":
      return finiteNumber(asset.brightness);
    case "rating":
      return finiteNumber(asset.rating);
    case "color_saturation":
      return selectedColorMetric(asset, sortColor, "saturation");
    case "color_area":
      return selectedColorMetric(asset, sortColor, "area");
  }
}

function positiveFinite(value: number | null): number | null {
  return value !== null && Number.isFinite(value) && value > 0 ? value : null;
}

function finiteNumber(value: number | null): number | null {
  return value !== null && Number.isFinite(value) ? value : null;
}
