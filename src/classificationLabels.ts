import type { SemanticLabelDescriptor } from "./types";

export type ClassificationValueKind = "primary" | "tag" | "tone" | "color" | "saturation";

export const PRIMARY_CATEGORY_OPTIONS = [
  ["photo_portrait", "人像"],
  ["photo_landscape", "风光"],
  ["photo_wildlife", "动物"],
  ["photo_still_life", "静物特写"],
  ["photo_other", "其他（含抽象）"],
] as const;

export const AUXILIARY_TAG_OPTIONS = [
  ["single_person", "单人"],
  ["multiple_people", "多人"],
  ["cat", "猫"],
  ["dog", "狗"],
  ["bird", "鸟"],
  ["other_animal", "其他动物"],
  ["car", "汽车"],
  ["bicycle", "自行车"],
  ["other_vehicle", "其他交通工具"],
  ["food", "美食"],
  ["plant", "植物"],
] as const;

export const SUBJECT_UNKNOWN_FILTER_ID = "subject_unknown";

const ACTIVE_PRIMARY_CATEGORY_IDS: ReadonlySet<string> = new Set(
  PRIMARY_CATEGORY_OPTIONS.map(([value]) => value),
);
const ACTIVE_AUXILIARY_TAG_IDS: ReadonlySet<string> = new Set(
  AUXILIARY_TAG_OPTIONS.map(([value]) => value),
);
const RETIRED_PRIMARY_CATEGORY_IDS: ReadonlySet<string> = new Set([
  "photo_street",
  "photo_vehicle",
  "photo_architecture",
  "photo_macro",
  "photo_abstract",
]);

export const TONE_OPTIONS = [
  ["low_key", "低调"],
  ["mid_tone", "中调"],
  ["balanced", "均衡"],
  ["high_key", "高调"],
] as const;

export const COLOR_OPTIONS = [
  ["red", "红色"],
  ["orange", "橙色"],
  ["yellow", "黄色"],
  ["green", "绿色"],
  ["cyan", "青色"],
  ["blue", "蓝色"],
  ["purple", "紫色"],
  ["neutral", "中性色"],
] as const;

export const SATURATION_OPTIONS = [
  ["low", "低饱和"],
  ["medium", "中饱和"],
  ["high", "高饱和"],
] as const;

const FALLBACK_LABELS = new Map<string, string>([
  ...PRIMARY_CATEGORY_OPTIONS,
  ...TONE_OPTIONS,
  ...COLOR_OPTIONS,
  ...SATURATION_OPTIONS,
  ...AUXILIARY_TAG_OPTIONS,
  // Compatibility labels for databases created before the photography-topic
  // taxonomy. They remain readable but are not offered as new choices.
  ["photo_street", "街拍"],
  ["photo_vehicle", "交通工具"],
  ["photo_architecture", "建筑"],
  ["photo_macro", "植物"],
  ["photo_abstract", "抽象艺术"],
  ["scene_nature", "自然风景与地貌"],
  ["scene_urban", "城市街道与社区"],
  ["scene_architecture", "建筑、地标与宗教"],
  ["scene_commerce", "餐饮与商业"],
  ["scene_residential", "居住与生活空间"],
  ["scene_public", "工作、教育、医疗与公共室内"],
  ["scene_transport", "交通、旅行与交通设施"],
  ["scene_sports", "运动、娱乐与活动"],
  ["scene_industrial", "工业、施工、能源与军事"],
  ["scene_agriculture", "农业、园林与户外休闲"],
  ["photo_urban", "城市街拍"],
  ["photo_commercial", "商业与静物"],
  ["photo_indoor", "室内与生活"],
  ["photo_travel", "旅行人文"],
  ["photo_event", "运动（历史标签）"],
  ["photo_transport", "交通工具"],
  ["photo_plant", "植物"],
  ["photo_documentary", "纪实（历史标签）"],
  ["unknown", "未分类（历史标签）"],
  [SUBJECT_UNKNOWN_FILTER_ID, "未知"],
  ["still_life", "静物"],
  ["screenshot", "截图"],
  ["mountain", "山"],
  ["water", "水体"],
  ["forest", "森林"],
  ["sunset", "日落"],
  ["other", "其他"],
  ["single_person", "单人"],
  ["multiple_people", "多人"],
  ["cat", "猫"],
  ["dog", "狗"],
  ["bird", "鸟"],
  ["other_animal", "其他动物"],
  ["car", "汽车"],
  ["bicycle", "自行车"],
  ["other_vehicle", "其他交通工具"],
  ["food", "美食"],
  ["plant", "植物"],
  // Retired 10-tag subject ids, kept readable for pre-migration rows.
  ["potted_plant", "花盆植物"],
  ["animal", "动物"],
  ["vehicle", "车辆"],
  ["scenery", "风景（历史派生）"],
  ["person", "单人"],
  ["portrait", "单人"],
  ["group", "多人"],
  ["landscape", "风景"],
  ["architecture", "建筑"],
  ["product", "产品"],
  ["animal", "动物"],
  ["pet", "动物"],
  ["document", "文档"],
]);

const LEGACY_PRIMARY_ALIASES = new Map<string, string>([
  ["portrait", "photo_portrait"],
  ["person", "photo_portrait"],
  ["landscape", "photo_landscape"],
  ["photo_urban", "photo_street"],
  ["street", "photo_street"],
  ["architecture", "photo_architecture"],
  ["product", "photo_still_life"],
  ["still_life", "photo_still_life"],
  ["photo_food", "photo_still_life"],
  ["photo_commercial", "photo_still_life"],
  ["photo_transport", "photo_vehicle"],
  ["photo_plant", "photo_macro"],
  ["animal", "photo_wildlife"],
  ["vehicle", "photo_vehicle"],
  ["plant", "photo_macro"],
  ["abstract", "photo_abstract"],
]);

const LEGACY_SUBJECT_ALIASES = new Map<string, string>([
  ["person", "single_person"],
  ["portrait", "single_person"],
  ["group", "multiple_people"],
  ["pet", "other_animal"],
]);

export function canonicalClassificationValue(
  value: string | null | undefined,
  kind: ClassificationValueKind,
): string | null | undefined {
  if (!value) return value;
  if (kind === "primary") {
    return LEGACY_PRIMARY_ALIASES.get(value) ?? value;
  }
  if (kind === "tag") {
    return LEGACY_SUBJECT_ALIASES.get(value) ?? value;
  }
  return value;
}

export function isRetiredPrimaryCategoryId(value: string): boolean {
  const canonicalValue = canonicalClassificationValue(value, "primary") ?? value;
  return RETIRED_PRIMARY_CATEGORY_IDS.has(canonicalValue);
}

export function classificationFieldLabel(field: string): string {
  switch (field) {
    case "primary_category":
      return "拍摄题材";
    case "auxiliary_tags":
      return "辅助标签";
    case "tone":
      return "影调";
    case "dominant_color_category":
      return "主色";
    case "saturation_level":
      return "饱和度级别";
    default:
      return "分类";
  }
}

export function classificationSourceLabel(source: string): string {
  switch (source) {
    case "auto":
      return "自动";
    case "manual":
      return "手动";
    case "mixed":
      return "混合";
    default:
      return "未设置";
  }
}

export function classificationValueLabel(
  value: string | null | undefined,
  kind: ClassificationValueKind,
  catalog: SemanticLabelDescriptor[] = [],
): string {
  if (!value) return "未设置";
  const canonicalValue = canonicalClassificationValue(value, kind) ?? value;
  const canonicalCatalogLabel = catalog.find(
    (item) => item.id === canonicalValue && catalogItemMatchesKind(item, kind),
  )?.displayName;
  if (canonicalCatalogLabel) return canonicalCatalogLabel;
  const fallbackLabel = FALLBACK_LABELS.get(canonicalValue);
  if (fallbackLabel && fallbackLabelMatchesKind(canonicalValue, kind)) {
    return fallbackLabel;
  }
  return fallbackValueLabel(kind);
}

export function classificationValuesLabel(
  values: string[] | null | undefined,
  kind: ClassificationValueKind,
  catalog: SemanticLabelDescriptor[] = [],
): string {
  if (!values?.length) return "未设置";
  return [...new Set(values.map((value) => canonicalClassificationValue(value, kind) ?? value))]
    .map((value) => classificationValueLabel(value, kind, catalog))
    .join("、");
}

export function primaryCategoryOptions(
  catalog: SemanticLabelDescriptor[],
  selectedValue?: string | null,
) {
  const canonicalSelectedValue = canonicalClassificationValue(selectedValue, "primary");
  const selectedCompatibilityOption =
    canonicalSelectedValue &&
    ACTIVE_PRIMARY_CATEGORY_IDS.has(canonicalSelectedValue) &&
    !catalog.some(
      (item) => item.id === canonicalSelectedValue && catalogItemMatchesKind(item, "primary"),
    ) &&
    canonicalSelectedValue !== "unknown"
      ? [
          {
            value: canonicalSelectedValue,
            label: classificationValueLabel(canonicalSelectedValue, "primary", catalog),
          },
        ]
      : [];
  return mergeOptions(
    PRIMARY_CATEGORY_OPTIONS.map(([value, label]) => ({ value, label })),
    [
      ...catalog
        .filter((item) => item.isPrimaryCategory && ACTIVE_PRIMARY_CATEGORY_IDS.has(item.id))
        .map((item) => ({ value: item.id, label: item.displayName })),
      ...selectedCompatibilityOption,
    ],
  );
}

export function auxiliaryTagOptions(
  catalog: SemanticLabelDescriptor[],
  selectedValues: string[] = [],
) {
  return mergeOptions(
    AUXILIARY_TAG_OPTIONS.map(([value, label]) => ({ value, label })),
    [
      ...catalog
        .filter((item) => item.categoryGroup === "subject" && ACTIVE_AUXILIARY_TAG_IDS.has(item.id))
        .map((item) => ({ value: item.id, label: item.displayName })),
      ...selectedValues
        .map((value) => {
          const canonicalValue = canonicalClassificationValue(value, "tag") ?? value;
          return {
            value: canonicalValue,
            label: classificationValueLabel(canonicalValue, "tag", catalog),
          };
        })
        .filter((option) => ACTIVE_AUXILIARY_TAG_IDS.has(option.value)),
    ],
  );
}

/** Subject filter options: the 11 stored labels plus the 未知 bucket. */
export function subjectFilterOptions(catalog: SemanticLabelDescriptor[]) {
  return [...auxiliaryTagOptions(catalog), { value: SUBJECT_UNKNOWN_FILTER_ID, label: "未知" }];
}

export function canonicalSubjectFilterValue(value: string): string {
  if (value === "potted_plant") return "plant";
  return canonicalClassificationValue(value, "tag") ?? value;
}

function mergeOptions(
  fallback: Array<{ value: string; label: string }>,
  catalogOptions: Array<{ id?: string; value?: string; displayName?: string; label?: string }>,
) {
  const options = [...fallback];
  for (const item of catalogOptions) {
    const value = item.value ?? item.id;
    const label = item.label ?? item.displayName;
    if (value && label && !options.some((option) => option.value === value)) {
      options.push({ value, label });
    }
  }
  return options;
}

function catalogItemMatchesKind(
  item: SemanticLabelDescriptor,
  kind: ClassificationValueKind,
): boolean {
  if (kind === "primary") {
    return item.categoryGroup === "scene" && item.isPrimaryCategory;
  }
  if (kind === "tag") {
    return item.categoryGroup === "subject" && !item.isPrimaryCategory;
  }
  return false;
}

function fallbackLabelMatchesKind(value: string, kind: ClassificationValueKind): boolean {
  if (kind === "primary") {
    return !ACTIVE_AUXILIARY_TAG_IDS.has(value);
  }
  if (kind === "tag") {
    return !ACTIVE_PRIMARY_CATEGORY_IDS.has(value) && !RETIRED_PRIMARY_CATEGORY_IDS.has(value);
  }
  return true;
}

function fallbackValueLabel(kind: ClassificationValueKind): string {
  switch (kind) {
    case "primary":
      return "未分类";
    case "tag":
      return "其他标签";
    case "tone":
      return "未知影调";
    case "color":
      return "其他颜色";
    case "saturation":
      return "未知饱和度";
  }
}
