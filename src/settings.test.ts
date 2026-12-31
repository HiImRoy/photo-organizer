import { describe, expect, it, vi } from "vitest";

import {
  DEFAULT_APP_SETTINGS,
  effectiveAnalysisBatchSize,
  normalizeAppSettings,
  persistAppSettings,
  readAppSettings,
  shortcutConflict,
  shortcutMatches,
  preferredAnalysisBackend,
} from "./settings";

describe("app settings", () => {
  it("defaults automatic advance off and preserves an explicit opt-in", () => {
    expect(normalizeAppSettings({}).autoAdvanceAfterMark).toBe(false);
    expect(normalizeAppSettings({ autoAdvanceAfterMark: true }).autoAdvanceAfterMark).toBe(true);
  });
  it("preserves cleared bindings across storage and normalizes shortcut case", () => {
    const settings = normalizeAppSettings({
      shortcuts: {
        ...DEFAULT_APP_SETTINGS.shortcuts,
        view: { grid: "", single: "F" },
        colors: { ...DEFAULT_APP_SETTINGS.shortcuts.colors, purple: "P" },
        ratingUp: "",
      },
    });
    expect(persistAppSettings(settings)).toBe(true);
    expect(readAppSettings().shortcuts.view).toEqual({ grid: "", single: "f" });
    expect(readAppSettings().shortcuts.colors.purple).toBe("p");
    expect(readAppSettings().shortcuts.ratingUp).toBe("");
    expect(shortcutMatches("F", "f")).toBe(true);
    expect(shortcutMatches("", "")).toBe(false);
    expect(shortcutMatches("ArrowLeft", "t")).toBe(false);
    window.localStorage.removeItem("photo-organizer-settings");
  });

  it("detects conflicts across browsing, ratings and colors without blocking the same binding", () => {
    const shortcuts = DEFAULT_APP_SETTINGS.shortcuts;
    expect(shortcutConflict(shortcuts, "colors.purple", "F")).toBe("单图预览");
    expect(shortcutConflict(shortcuts, "view.single", "6")).toBe("红色");
    expect(shortcutConflict(shortcuts, "view.single", "F")).toBeNull();
    expect(shortcutConflict(shortcuts, "view.single", "")).toBeNull();
  });

  it("reports storage failures to the caller", () => {
    const write = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage unavailable");
    });
    try {
      expect(persistAppSettings(DEFAULT_APP_SETTINGS)).toBe(false);
    } finally {
      write.mockRestore();
    }
  });
  it("migrates older stored settings to the current display defaults", () => {
    const settings = normalizeAppSettings({ importWorkerCount: 1, analysisBatchSize: 8 });

    expect(settings.startupView).toBe("grid");
    expect(settings.defaultGridColumns).toBe(6);
    expect(settings.importWorkerCount).toBe(1);
    expect(settings.analysisBatchSize).toBe(8);
  });

  it("normalizes startup display values to supported choices", () => {
    expect(normalizeAppSettings({ startupView: "single", defaultGridColumns: 9 })).toMatchObject({
      startupView: "single",
      defaultGridColumns: 10,
    });
    expect(normalizeAppSettings({ defaultGridColumns: 99 }).defaultGridColumns).toBe(12);
    expect(normalizeAppSettings(DEFAULT_APP_SETTINGS)).toEqual(DEFAULT_APP_SETTINGS);
  });
  it("snaps the configured batch to the 1-128 power-of-two ladder", () => {
    expect(normalizeAppSettings({ analysisBatchSize: 32 }).analysisBatchSize).toBe(32);
    expect(normalizeAppSettings({ analysisBatchSize: 64 }).analysisBatchSize).toBe(64);
    expect(normalizeAppSettings({ analysisBatchSize: 128 }).analysisBatchSize).toBe(128);
    expect(normalizeAppSettings({ analysisBatchSize: 24 }).analysisBatchSize).toBe(16);
    expect(normalizeAppSettings({ analysisBatchSize: 96 }).analysisBatchSize).toBe(64);
    expect(normalizeAppSettings({ analysisBatchSize: 999 }).analysisBatchSize).toBe(128);
  });

  it("keeps the CPU execution cap at 8 whatever is configured", () => {
    expect(effectiveAnalysisBatchSize(32, { directml: { state: "not_configured" } }, false)).toBe(
      8,
    );
    expect(effectiveAnalysisBatchSize(128, { directml: { state: "ready" } }, false)).toBe(8);
  });

  it("honours any target up to the standard window when live memory is unknown", () => {
    const capabilities = { directml: { state: "ready" } };

    expect(effectiveAnalysisBatchSize(8, capabilities, true)).toBe(8);
    expect(effectiveAnalysisBatchSize(32, capabilities, true)).toBe(32);
    expect(effectiveAnalysisBatchSize(128, capabilities, true)).toBe(32);
  });

  it("uses the measured video-memory ceiling instead of the old capacity gate", () => {
    const capabilities = {
      directml: { state: "ready" },
      recommendedAnalysisBatchSize: 16,
      highCapacityBatchCeiling: 67,
    };

    expect(effectiveAnalysisBatchSize(16, capabilities, true)).toBe(16);
    expect(effectiveAnalysisBatchSize(32, capabilities, true)).toBe(32);
    expect(effectiveAnalysisBatchSize(64, capabilities, true)).toBe(64);
    expect(effectiveAnalysisBatchSize(128, capabilities, true)).toBe(64);
  });

  it("never reports an off-ladder batch for a busy adapter", () => {
    const capabilities = {
      directml: { state: "ready" },
      highCapacityBatchCeiling: 20,
      adapterMemory: {
        budgetBytes: 8 * 1024 ** 3,
        currentUsageBytes: 5 * 1024 ** 3,
        availableBytes: 3 * 1024 ** 3,
      },
    };

    expect(effectiveAnalysisBatchSize(32, capabilities, true)).toBe(16);
    expect(effectiveAnalysisBatchSize(128, capabilities, true)).toBe(16);
  });

  it("selects DirectML only after the provider is ready and enabled", () => {
    expect(preferredAnalysisBackend({ directml: { state: "error" } }, true)).toBe("cpu");
    expect(preferredAnalysisBackend({ directml: { state: "ready" } }, false)).toBe("cpu");
    expect(preferredAnalysisBackend({ directml: { state: "ready" } }, true)).toBe("direct_ml");
  });
});
