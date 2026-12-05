import { describe, expect, it } from "vitest";

import { emptyAssetFilter } from "../types";
import {
  fixtureAssetPage,
  visualCopyExportPlanFixture,
  visualFixtureFromSearch,
} from "./visual-fixture";

describe("visual fixture rating filters", () => {
  it("returns the selected star and every higher star", () => {
    const fixture = visualFixtureFromSearch("?visual-fixture=library");
    expect(fixture).not.toBeNull();

    const page = fixtureAssetPage(fixture as NonNullable<typeof fixture>, {
      sort: "file_name",
      direction: "asc",
      page: 1,
      pageSize: 200,
      filter: { ...emptyAssetFilter, ratings: [3] },
    });

    expect(page.total).toBe(1);
    expect(page.items[0]?.rating).toBe(4);
  });

  it("projects retired topic history to Other without inventing an Other score row", () => {
    const fixture = visualFixtureFromSearch("?visual-fixture=library");
    expect(fixture).not.toBeNull();

    const value = fixture as NonNullable<typeof fixture>;
    expect(
      value.semanticCatalog
        .filter((label) => label.categoryGroup === "scene" && label.isPrimaryCategory)
        .map((label) => [label.id, label.displayName]),
    ).toEqual([
      ["photo_portrait", "人像"],
      ["photo_landscape", "风光"],
      ["photo_wildlife", "动物"],
      ["photo_still_life", "静物特写"],
      ["photo_other", "其他（含抽象）"],
    ]);

    const otherAsset = value.assets.find(
      (asset) => asset.classification.primaryCategory.effective === "photo_other",
    );
    expect(otherAsset).toBeDefined();
    expect(otherAsset?.semanticLabels.map((label) => label.labelId)).not.toContain("photo_other");
    expect(otherAsset?.semanticLabels.some((label) => label.taxonomyVersion.endsWith("-v6"))).toBe(
      true,
    );
    expect(value.semanticGroups.find((group) => group.labelId === "photo_other")?.assetCount).toBe(
      7,
    );
  });
});

describe("copy export visual fixture", () => {
  it("keeps the organization preview query backed by the existing read-only library fixture", () => {
    const fixture = visualFixtureFromSearch("?visual-fixture=organization");

    expect(fixture?.scenario).toBe("organization");
    expect(fixture?.libraries).toHaveLength(1);
    expect(fixture?.assets.length).toBeGreaterThan(0);
  });

  it("contains a nested long Unicode path and a non-empty file mapping", () => {
    const fixture = visualCopyExportPlanFixture();
    const nestedFolder = fixture.summary.tree.children[0];

    expect(fixture.summary.targetRoot).toContain("2026 夏日行程");
    expect(nestedFolder?.name).toContain("巴塞罗那海岸线");
    expect(nestedFolder?.children[0]?.name).toContain("café 与 финальная подборка");
    expect(fixture.items).toHaveLength(2);
    expect(fixture.items[0]?.targetRelativePath).toContain("青岛海岸");
    expect(fixture.summary.blockedCount).toBe(2);
    expect(fixture.items[0]?.issues[0]?.detail).toContain("目标文件夹已存在");
  });
});
