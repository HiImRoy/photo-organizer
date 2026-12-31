import { describe, expect, it } from "vitest";

import { emptyAssetFilter, type ColorCandidate } from "../types";
import { assetQueryFromV1, createAssetQueryV1 } from "../query";
import {
  fixtureAssetPage,
  fixtureAssetNeighbor,
  fixtureCaptureMetadataOptions,
  fixtureSubjectCounts,
  fixtureThumbnail,
  visualCopyExportPlanFixture,
  visualFixtureFromSearch,
} from "./visual-fixture";

describe("large-library visual fixture", () => {
  it("paginates a large generated library with stable default-sort endpoints", () => {
    const fixture = visualFixtureFromSearch("?visual-fixture=large-library");
    expect(fixture).not.toBeNull();

    const value = fixture as NonNullable<typeof fixture>;
    const query = createAssetQueryV1(9100);
    const pageOptions = {
      sort: query.sort,
      direction: query.direction,
      pageSize: query.pageSize,
      filter: emptyAssetFilter,
    } as const;
    const firstPage = fixtureAssetPage(value, { ...pageOptions, page: 1 });
    const lastPage = fixtureAssetPage(value, {
      ...pageOptions,
      page: Math.ceil(value.assets.length / query.pageSize),
    });
    const bottomAsset = lastPage.items.at(-1);

    expect(value.libraries[0]?.assetCount).toBe(27_400);
    expect(value.assets).toHaveLength(27_400);
    expect(firstPage.total).toBe(27_400);
    expect(firstPage.items[0]?.fileName).toBe("Fixture-27400.jpg");
    expect(bottomAsset).toMatchObject({ id: 100_000, fileName: "Fixture-00001.jpg" });
    expect(fixtureThumbnail(bottomAsset!.id)).toMatch(/^data:image\/svg\+xml;charset=utf-8,/);
    expect(
      fixtureAssetNeighbor(value, assetQueryFromV1(query), bottomAsset!.id, "previous"),
    ).toMatchObject({ id: 100_001, fileName: "Fixture-00002.jpg" });
    expect(
      fixtureAssetNeighbor(
        value,
        assetQueryFromV1({
          ...query,
          filter: { ...emptyAssetFilter, search: "Fixture-00001" },
        }),
        bottomAsset!.id,
        "next",
      ),
    ).toBeNull();
  });
});

describe("visual fixture rating filters", () => {
  it("matches comparison, unlabelled, geometry, formats and overnight time filters", () => {
    const fixture = visualFixtureFromSearch("?visual-fixture=library")!;
    const base = fixture.assets[0];
    const scoped = {
      ...fixture,
      assets: [
        {
          ...base,
          id: 1,
          rating: 0,
          colorLabel: null,
          width: 3000,
          height: 2000,
          extension: "jpeg",
          captureTime: "2026-01-01T23:30:00",
        },
        {
          ...base,
          id: 2,
          rating: 3,
          colorLabel: "red" as const,
          width: 2000,
          height: 3000,
          extension: "png",
          captureTime: "2026-01-02T01:00:00",
        },
        {
          ...base,
          id: 3,
          rating: 5,
          colorLabel: null,
          width: 3000,
          height: 2000,
          extension: "jpg",
          captureTime: "2026-01-02",
        },
      ],
    };
    const ids = (filter: Partial<typeof emptyAssetFilter>) =>
      fixtureAssetPage(scoped, {
        sort: "file_name",
        direction: "asc",
        page: 1,
        pageSize: 20,
        filter: { ...emptyAssetFilter, ...filter },
      }).items.map((asset) => asset.id);
    expect(ids({ ratings: [3], ratingComparison: "eq" })).toEqual([2]);
    expect(ids({ ratings: [3], ratingComparison: "lte" })).toEqual([1, 2]);
    expect(ids({ ratings: [0], ratingComparison: "eq", unlabeledOnly: true })).toEqual([1]);
    expect(
      ids({
        orientations: ["portrait"],
        aspectRatios: ["3:2"],
        formats: ["png"],
        minLongEdge: 3000,
      }),
    ).toEqual([2]);
    expect(ids({ formats: ["jpg"], capturedTimeFrom: "22:00", capturedTimeTo: "02:00" })).toEqual([
      1,
    ]);
    expect(ids({ maxLongEdge: 2999 })).toEqual([]);
  });

  it("counts subjects independently of included and excluded subject filters", () => {
    const fixture = visualFixtureFromSearch("?visual-fixture=library")!;
    const query = assetQueryFromV1(createAssetQueryV1(9100));
    expect(
      fixtureSubjectCounts(fixture, {
        ...query,
        filter: {
          ...query.filter,
          auxiliaryTags: ["single_person"],
          excludedAuxiliaryTags: ["plant"],
        },
      }),
    ).toEqual(fixtureSubjectCounts(fixture, query));
  });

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

describe("capture metadata visual facets", () => {
  it("counts full-library options after other filters while excluding the requested field", () => {
    const fixture = visualFixtureFromSearch("?visual-fixture=library");
    expect(fixture).not.toBeNull();
    const query = assetQueryFromV1({
      ...createAssetQueryV1(9100),
      filter: {
        ...emptyAssetFilter,
        captureMetadata: {
          ...emptyAssetFilter.captureMetadata!,
          camera: ["removed old camera"],
          lens: ["XF16-55mmF2.8"],
        },
      },
    });

    const cameras = fixtureCaptureMetadataOptions(
      fixture as NonNullable<typeof fixture>,
      query,
      "camera",
    );

    expect(cameras).toEqual([{ value: "FUJIFILM X-T5", label: "FUJIFILM X-T5", assetCount: 9 }]);
  });
});

describe("visual fixture metadata sorting", () => {
  it("keeps positive numeric values ordered with nulls last and stable filename/id ties", () => {
    const source = visualFixtureFromSearch("?visual-fixture=library");
    expect(source).not.toBeNull();
    const [first, second, third, fourth, fifth] = (source as NonNullable<typeof source>).assets;
    const fixture = {
      ...(source as NonNullable<typeof source>),
      assets: [
        { ...first!, id: 8, fileName: "same.jpg", focalLength: 35 },
        { ...second!, id: 3, fileName: "same.jpg", focalLength: 35 },
        { ...third!, id: 5, fileName: "a.jpg", focalLength: 35 },
        { ...fourth!, id: 4, fileName: "high.jpg", focalLength: 50 },
        { ...fifth!, id: 1, fileName: "z.jpg", focalLength: null },
      ],
    };
    const ids = (direction: "asc" | "desc") =>
      fixtureAssetPage(fixture, {
        sort: "focal_length",
        direction,
        page: 1,
        pageSize: 20,
        filter: emptyAssetFilter,
      }).items.map((asset) => asset.id);

    expect(ids("asc")).toEqual([5, 3, 8, 4, 1]);
    expect(ids("desc")).toEqual([4, 5, 3, 8, 1]);
  });

  it("sorts selected-color area and HSL saturation from coverage clusters only", () => {
    const source = visualFixtureFromSearch("?visual-fixture=library");
    expect(source).not.toBeNull();
    const [first, second, third, fourth] = (source as NonNullable<typeof source>).assets;
    const makeCandidate = (
      category: string,
      color: string,
      areaCoverage: number,
    ): ColorCandidate => ({
      rank: 1,
      color,
      category,
      areaCoverage,
      saliencyCoverage: areaCoverage,
      localContrast: 0,
      chroma: 0,
      spatialCoherence: 0,
    });
    const withPalette = (asset: NonNullable<typeof first>, candidates: ColorCandidate[]) => ({
      ...asset,
      colorPalette: { algorithmVersion: "test", coveragePalette: candidates, prominentPalette: [] },
    });
    const fixture = {
      ...(source as NonNullable<typeof source>),
      assets: [
        withPalette({ ...first!, id: 1, fileName: "A split red.jpg" }, [
          makeCandidate("ReD", "#ff0000", 0.7),
          makeCandidate("red", "#808080", 0.7),
        ]),
        withPalette({ ...second!, id: 2, fileName: "B muted red.jpg" }, [
          makeCandidate("red", "#808080", 0.4),
        ]),
        withPalette({ ...third!, id: 3, fileName: "No red.jpg" }, [
          makeCandidate("blue", "#0000ff", 0.8),
        ]),
        withPalette({ ...fourth!, id: 4, fileName: "Invalid swatch.jpg" }, [
          makeCandidate("red", "not-hex", 0.6),
        ]),
      ],
    };
    const ids = (sort: "color_area" | "color_saturation", direction: "asc" | "desc") =>
      fixtureAssetPage(fixture, {
        sort,
        sortColor: "red",
        direction,
        page: 1,
        pageSize: 20,
        filter: emptyAssetFilter,
      }).items.map((asset) => asset.id);

    expect(ids("color_area", "asc")).toEqual([2, 4, 1, 3]);
    expect(ids("color_area", "desc")).toEqual([1, 4, 2, 3]);
    expect(ids("color_saturation", "asc")).toEqual([2, 1, 4, 3]);
    expect(ids("color_saturation", "desc")).toEqual([1, 2, 4, 3]);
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
