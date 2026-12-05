import { describe, expect, it } from "vitest";

import {
  auxiliaryTagOptions,
  canonicalClassificationValue,
  classificationSourceLabel,
  classificationValueLabel,
  COLOR_OPTIONS,
  primaryCategoryOptions,
  TONE_OPTIONS,
} from "./classificationLabels";

describe("classification display labels", () => {
  it("uses Chinese labels for stored classification ids", () => {
    expect(classificationValueLabel("landscape", "primary")).toBe("风光");
    expect(classificationValueLabel("mid_tone", "tone")).toBe("中调");
    expect(classificationValueLabel("neutral", "color")).toBe("中性色");
    expect(classificationValueLabel("medium", "saturation")).toBe("中饱和");
    expect(classificationSourceLabel("manual")).toBe("手动");
  });

  it("resolves overlapping topic and subject ids within their own layer", () => {
    const catalog = [
      {
        id: "photo_vehicle",
        displayName: "交通工具",
        categoryGroup: "scene",
        threshold: 0.22,
        isPrimaryCategory: true,
        taxonomyVersion: "current",
      },
      {
        id: "vehicle",
        displayName: "车辆",
        categoryGroup: "subject",
        threshold: 0.4,
        isPrimaryCategory: false,
        taxonomyVersion: "current",
      },
    ];

    expect(classificationValueLabel("vehicle", "primary", catalog)).toBe("交通工具");
    expect(classificationValueLabel("vehicle", "tag", catalog)).toBe("车辆");
    expect(classificationValueLabel("photo_vehicle", "tag", catalog)).toBe("其他标签");
    expect(classificationValueLabel("not-a-real-label", "primary", catalog)).toBe("未分类");
  });

  it("exposes selectable Chinese options instead of free text values", () => {
    expect(primaryCategoryOptions([])).toEqual([
      { value: "photo_portrait", label: "人像" },
      { value: "photo_landscape", label: "风光" },
      { value: "photo_wildlife", label: "动物" },
      { value: "photo_still_life", label: "静物特写" },
      { value: "photo_other", label: "其他（含抽象）" },
    ]);
    expect(primaryCategoryOptions([])).not.toContainEqual({
      value: "photo_food",
      label: "美食",
    });
    expect(primaryCategoryOptions([])).not.toContainEqual({
      value: "photo_activity",
      label: "运动",
    });
    expect(primaryCategoryOptions([])).not.toContainEqual({
      value: "photo_document",
      label: "文档截图",
    });
    expect(primaryCategoryOptions([])).not.toContainEqual({
      value: "photo_documentary",
      label: "纪实与工业",
    });
    expect(primaryCategoryOptions([])).not.toContainEqual({ value: "unknown", label: "未知" });
    expect(auxiliaryTagOptions([])).not.toContainEqual({ value: "night", label: "夜景" });
    expect(auxiliaryTagOptions([])).not.toContainEqual({ value: "mountain", label: "山" });
    expect(auxiliaryTagOptions([])).toContainEqual({ value: "single_person", label: "单人" });
    expect(auxiliaryTagOptions([])).toContainEqual({ value: "multiple_people", label: "多人" });
    expect(auxiliaryTagOptions([])).toContainEqual({ value: "vehicle", label: "车辆" });
    expect(auxiliaryTagOptions([])).toContainEqual({ value: "food", label: "食物" });
    expect(auxiliaryTagOptions([])).toContainEqual({ value: "plant", label: "植物" });
    expect(auxiliaryTagOptions([])).not.toContainEqual({ value: "scenery", label: "风景" });
    expect(auxiliaryTagOptions([])).not.toContainEqual({ value: "person", label: "人物" });
    expect(auxiliaryTagOptions([])).not.toContainEqual({ value: "portrait", label: "人像" });
    expect(auxiliaryTagOptions([])).not.toContainEqual({ value: "pet", label: "宠物" });
    expect(TONE_OPTIONS).toContainEqual(["balanced", "均衡"]);
    expect(COLOR_OPTIONS).toContainEqual(["blue", "蓝色"]);
  });

  it("keeps historical labels readable without offering them as new choices", () => {
    expect(classificationValueLabel("mountain", "tag")).toBe("山");
    expect(classificationValueLabel("still_life", "tag")).toBe("静物");
    expect(classificationValueLabel("person", "tag")).toBe("单人");
    expect(classificationValueLabel("pet", "tag")).toBe("动物");
    expect(classificationValueLabel("food", "tag")).toBe("食物");
    expect(classificationValueLabel("unknown", "primary")).toBe("未分类（历史标签）");
    expect(classificationValueLabel("photo_documentary", "primary")).toBe("纪实（历史标签）");
    expect(classificationValueLabel("photo_street", "primary")).toBe("街拍");
    expect(classificationValueLabel("street", "primary")).toBe("街拍");
    expect(classificationValueLabel("photo_vehicle", "primary")).toBe("交通工具");
    expect(classificationValueLabel("vehicle", "primary")).toBe("交通工具");
    expect(classificationValueLabel("photo_architecture", "primary")).toBe("建筑");
    expect(classificationValueLabel("photo_macro", "primary")).toBe("植物");
    expect(classificationValueLabel("photo_abstract", "primary")).toBe("抽象艺术");
    expect(classificationValueLabel("abstract", "primary")).toBe("抽象艺术");
    expect(classificationValueLabel("photo_other", "primary")).toBe("其他（含抽象）");
    expect(canonicalClassificationValue("photo_abstract", "primary")).toBe("photo_abstract");
  });

  it("keeps active option sets closed even when catalog contains legacy values", () => {
    const catalog = [
      {
        id: "photo_food",
        displayName: "美食",
        categoryGroup: "scene",
        threshold: 0.2,
        isPrimaryCategory: true,
        taxonomyVersion: "legacy",
      },
      {
        id: "photo_street",
        displayName: "街拍",
        categoryGroup: "scene",
        threshold: 0.2,
        isPrimaryCategory: true,
        taxonomyVersion: "current",
      },
      {
        id: "photo_vehicle",
        displayName: "交通工具",
        categoryGroup: "scene",
        threshold: 0.22,
        isPrimaryCategory: true,
        taxonomyVersion: "current",
      },
      {
        id: "photo_architecture",
        displayName: "建筑",
        categoryGroup: "scene",
        threshold: 0.2,
        isPrimaryCategory: true,
        taxonomyVersion: "current",
      },
      {
        id: "photo_macro",
        displayName: "植物",
        categoryGroup: "scene",
        threshold: 0.2,
        isPrimaryCategory: true,
        taxonomyVersion: "current",
      },
      {
        id: "photo_abstract",
        displayName: "抽象艺术",
        categoryGroup: "scene",
        threshold: 0.2,
        isPrimaryCategory: true,
        taxonomyVersion: "current",
      },
      {
        id: "vehicle",
        displayName: "车辆",
        categoryGroup: "subject",
        threshold: 0.4,
        isPrimaryCategory: false,
        taxonomyVersion: "legacy",
      },
      {
        id: "night",
        displayName: "夜景",
        categoryGroup: "context",
        threshold: 0.4,
        isPrimaryCategory: false,
        taxonomyVersion: "legacy",
      },
    ];

    expect(primaryCategoryOptions(catalog, "photo_food")).toEqual([
      { value: "photo_portrait", label: "人像" },
      { value: "photo_landscape", label: "风光" },
      { value: "photo_wildlife", label: "动物" },
      { value: "photo_still_life", label: "静物特写" },
      { value: "photo_other", label: "其他（含抽象）" },
    ]);
    expect(primaryCategoryOptions(catalog, "photo_street")).not.toContainEqual({
      value: "photo_street",
      label: "街拍",
    });
    expect(primaryCategoryOptions(catalog, "vehicle")).not.toContainEqual({
      value: "photo_vehicle",
      label: "交通工具",
    });
    for (const retiredId of ["photo_architecture", "photo_macro", "photo_abstract"]) {
      expect(primaryCategoryOptions(catalog)).not.toContainEqual(
        expect.objectContaining({ value: retiredId }),
      );
    }
    expect(auxiliaryTagOptions(catalog, ["vehicle", "pet", "scenery"])).toEqual([
      { value: "single_person", label: "单人" },
      { value: "multiple_people", label: "多人" },
      { value: "animal", label: "动物" },
      { value: "vehicle", label: "车辆" },
      { value: "food", label: "食物" },
      { value: "plant", label: "植物" },
    ]);
  });
});
