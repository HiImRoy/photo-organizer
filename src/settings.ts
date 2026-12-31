export type AppThemeMode = "dark" | "light";

export type RatingShortcut = "0" | "1" | "2" | "3" | "4" | "5";
export type ColorShortcut = "red" | "yellow" | "green" | "blue" | "purple";
export type ViewShortcut = "grid" | "single";

export interface AppShortcuts {
  view: Record<ViewShortcut, string>;
  ratings: Record<RatingShortcut, string>;
  colors: Record<ColorShortcut, string>;
  ratingDown: string;
  ratingUp: string;
}

export interface AppSettings {
  startupView: ViewShortcut;
  autoAdvanceAfterMark: boolean;
  defaultGridColumns: number;
  importWorkerCount: number;
  analysisBatchSize: number;
  gpuAccelerationEnabled: boolean;
  /**
   * Settings schema version. Version 1 stored `gpuAccelerationEnabled: false`
   * as the default; version 2 flips the default to on. Stored settings without
   * this field are treated as version 1 and migrated once.
   */
  settingsVersion: number;
  shortcuts: AppShortcuts;
}

export const SETTINGS_STORAGE_KEY = "photo-organizer-settings";

export const SETTINGS_VERSION = 2;

export const DEFAULT_APP_SETTINGS: AppSettings = {
  startupView: "grid",
  autoAdvanceAfterMark: false,
  defaultGridColumns: 6,
  importWorkerCount: 2,
  analysisBatchSize: 4,
  gpuAccelerationEnabled: true,
  settingsVersion: SETTINGS_VERSION,
  shortcuts: {
    view: {
      grid: "g",
      single: "f",
    },
    ratings: {
      "0": "0",
      "1": "1",
      "2": "2",
      "3": "3",
      "4": "4",
      "5": "5",
    },
    colors: {
      red: "6",
      yellow: "7",
      green: "8",
      blue: "9",
      purple: "",
    },
    ratingDown: "[",
    ratingUp: "]",
  },
};

const ratingShortcuts: RatingShortcut[] = ["0", "1", "2", "3", "4", "5"];
const colorShortcuts: ColorShortcut[] = ["red", "yellow", "green", "blue", "purple"];
const viewShortcuts: ViewShortcut[] = ["grid", "single"];

export function readAppSettings(): AppSettings {
  if (typeof window === "undefined") return cloneDefaultSettings();
  try {
    const raw = window.localStorage.getItem(SETTINGS_STORAGE_KEY);
    if (!raw) return cloneDefaultSettings();
    return normalizeAppSettings(JSON.parse(raw) as Partial<AppSettings>);
  } catch {
    return cloneDefaultSettings();
  }
}

export function persistAppSettings(settings: AppSettings): boolean {
  try {
    window.localStorage.setItem(SETTINGS_STORAGE_KEY, JSON.stringify(settings));
    return true;
  } catch {
    return false;
  }
}

export function normalizeAppSettings(input: Partial<AppSettings>): AppSettings {
  const inputShortcuts = (input.shortcuts ?? {}) as Partial<AppShortcuts>;
  const inputViews = (inputShortcuts.view ?? {}) as Partial<Record<ViewShortcut, string>>;
  const inputRatings = (inputShortcuts.ratings ?? {}) as Partial<Record<RatingShortcut, string>>;
  const inputColors = (inputShortcuts.colors ?? {}) as Partial<Record<ColorShortcut, string>>;
  const view = Object.fromEntries(
    viewShortcuts.map((shortcut) => [
      shortcut,
      normalizeShortcut(inputViews[shortcut], shortcut === "grid" ? "g" : "f"),
    ]),
  ) as Record<ViewShortcut, string>;
  const ratings = Object.fromEntries(
    ratingShortcuts.map((rating) => [rating, normalizeShortcut(inputRatings[rating], rating)]),
  ) as Record<RatingShortcut, string>;
  const colors = Object.fromEntries(
    colorShortcuts.map((color) => [
      color,
      normalizeShortcut(inputColors[color], DEFAULT_APP_SETTINGS.shortcuts.colors[color]),
    ]),
  ) as Record<ColorShortcut, string>;

  return {
    startupView: input.startupView === "single" ? "single" : "grid",
    autoAdvanceAfterMark: input.autoAdvanceAfterMark === true,
    defaultGridColumns: normalizeGridColumns(input.defaultGridColumns),
    importWorkerCount: clampInteger(input.importWorkerCount, 1, 2, 2),
    analysisBatchSize: normalizeAnalysisBatchSize(input.analysisBatchSize),
    // Version 1 settings always carried `false`; migrate them to the new
    // default once. From version 2 on, an explicit `false` is a user choice.
    gpuAccelerationEnabled:
      input.settingsVersion === undefined || input.settingsVersion < SETTINGS_VERSION
        ? true
        : input.gpuAccelerationEnabled !== false,
    settingsVersion: SETTINGS_VERSION,
    shortcuts: {
      view,
      ratings,
      colors,
      ratingDown: normalizeShortcut(inputShortcuts.ratingDown, "["),
      ratingUp: normalizeShortcut(inputShortcuts.ratingUp, "]"),
    },
  };
}

export const CPU_ANALYSIS_BATCH_MAX = 8;
/** Every batch tier the settings dialog offers. */
export const ANALYSIS_BATCH_OPTIONS = [1, 2, 4, 8, 16, 32, 64, 128] as const;
export const GPU_ANALYSIS_BATCH_MAX = 128;
/** Largest tier the backend accepts without live video-memory data. */
export const GPU_STANDARD_ANALYSIS_BATCH_MAX = 32;

export type AnalysisBackend = "cpu" | "direct_ml";

export type AnalysisGpuAdapterMemory = {
  budgetBytes: number;
  currentUsageBytes: number;
  availableBytes: number;
};

export type AnalysisGpuCapabilities = {
  directml: { state: string };
  recommendedAnalysisBatchSize?: number;
  /** Highest batch the live video-memory budget can still afford. */
  highCapacityBatchCeiling?: number;
  adapterMemory?: AnalysisGpuAdapterMemory | null;
};

export function preferredAnalysisBackend(
  capabilities: AnalysisGpuCapabilities | null,
  gpuAccelerationEnabled: boolean,
): AnalysisBackend {
  return gpuAccelerationEnabled && capabilities?.directml.state === "ready" ? "direct_ml" : "cpu";
}

function largestBatchTierAtMost(cap: number) {
  let tier: number = ANALYSIS_BATCH_OPTIONS[0];
  for (const candidate of ANALYSIS_BATCH_OPTIONS) {
    if (candidate <= cap) tier = candidate;
  }
  return tier;
}

/**
 * Largest tier the current video-memory budget can actually run.
 *
 * Payloads without a live ceiling (older cached capabilities, or an adapter
 * Windows could not query) fall back to the standard 1-32 window; the CPU
 * backend never exceeds 8.
 */
export function analysisBatchLimit(
  capabilities: AnalysisGpuCapabilities | null,
  gpuAccelerationEnabled: boolean,
) {
  if (!gpuAccelerationEnabled || capabilities?.directml.state !== "ready") {
    return CPU_ANALYSIS_BATCH_MAX;
  }
  const ceiling = capabilities?.highCapacityBatchCeiling;
  const budget =
    typeof ceiling === "number" && Number.isFinite(ceiling) && ceiling > 0
      ? Math.min(GPU_ANALYSIS_BATCH_MAX, Math.floor(ceiling))
      : GPU_STANDARD_ANALYSIS_BATCH_MAX;
  return largestBatchTierAtMost(budget);
}

export function formatVideoMemory(bytes: number | null | undefined) {
  if (typeof bytes !== "number" || !Number.isFinite(bytes) || bytes < 0) return null;
  return (bytes / 1024 ** 3).toFixed(1) + " GiB";
}

/**
 * The batch that will really run: the configured tier, lowered to the largest
 * tier the budget affords. Over-budget targets are never rejected up front, so
 * the user can pick 32/64/128 and still get a valid run.
 */
export function effectiveAnalysisBatchSize(
  configuredBatchSize: number,
  capabilities: AnalysisGpuCapabilities | null,
  gpuAccelerationEnabled: boolean,
) {
  const limit = analysisBatchLimit(capabilities, gpuAccelerationEnabled);
  return largestBatchTierAtMost(Math.min(Math.max(1, configuredBatchSize), limit));
}

function normalizeAnalysisBatchSize(value: unknown) {
  const parsed = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(parsed)) return 4;
  const rounded = Math.round(parsed);
  return ANALYSIS_BATCH_OPTIONS.reduce((nearest, candidate) =>
    Math.abs(candidate - rounded) < Math.abs(nearest - rounded) ? candidate : nearest,
  );
}

function normalizeGridColumns(value: unknown) {
  const parsed = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(parsed)) return 6;
  return Math.round(Math.min(12, Math.max(2, parsed)) / 2) * 2;
}
function cloneDefaultSettings(): AppSettings {
  return normalizeAppSettings(DEFAULT_APP_SETTINGS);
}

function normalizeShortcut(value: unknown, fallback: string) {
  if (typeof value !== "string") return fallback;
  return normalizeShortcutKey(value);
}

/** Bindings are case-insensitive. An empty string explicitly disables a binding. */
export function normalizeShortcutKey(value: string): string {
  return Array.from(value.trim().toLowerCase()).at(-1) ?? "";
}

export function shortcutMatches(eventKey: string, binding: string): boolean {
  return (
    normalizeShortcutKey(binding) !== "" &&
    normalizeShortcutKey(eventKey) === normalizeShortcutKey(binding) &&
    Array.from(eventKey).length === 1
  );
}

export function shortcutConflict(
  shortcuts: AppShortcuts,
  bindingId: string,
  value: string,
): string | null {
  const key = normalizeShortcutKey(value);
  if (!key) return null;
  const entries: Array<[string, string, string]> = [
    ["view.grid", shortcuts.view.grid, "多图预览"],
    ["view.single", shortcuts.view.single, "单图预览"],
    ...ratingShortcuts.map((rating): [string, string, string] => [
      `ratings.${rating}`,
      shortcuts.ratings[rating],
      rating === "0" ? "清除星级" : `${rating} 星`,
    ]),
    ...colorShortcuts.map((color): [string, string, string] => [
      `colors.${color}`,
      shortcuts.colors[color],
      { red: "红色", yellow: "黄色", green: "绿色", blue: "蓝色", purple: "紫色" }[color],
    ]),
    ["ratingDown", shortcuts.ratingDown, "降低一级"],
    ["ratingUp", shortcuts.ratingUp, "提高一级"],
  ];
  return (
    entries.find(([id, binding]) => id !== bindingId && shortcutMatches(key, binding))?.[2] ?? null
  );
}

function clampInteger(value: unknown, min: number, max: number, fallback: number) {
  const parsed = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(parsed)) return fallback;
  return Math.round(Math.min(max, Math.max(min, parsed)));
}
