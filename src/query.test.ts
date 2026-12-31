import { describe, expect, it } from "vitest";

import { emptyAssetFilter } from "./types";
import {
  assetQueryFromV1,
  createAssetQueryV1,
  describeAssetScopeV1,
  normalizeAssetQueryV1,
  stableAssetIds,
  updateAssetQueryBrowseRoot,
  updateAssetQueryFilter,
  updateAssetQueryPage,
  updateAssetQuerySort,
} from "./query";

describe("AssetQueryV1", () => {
  it("normalizes manual marks and gives excluded subjects priority", () => {
    const query = createAssetQueryV1(7);
    const normalized = updateAssetQueryFilter(query, {
      ...query.filter,
      auxiliaryTags: ["plant", "cat", "cat"],
      excludedAuxiliaryTags: ["plant", "plant"],
      ratings: [0],
      ratingComparison: "eq",
      colorLabels: ["red"],
      unlabeledOnly: true,
    });
    expect(normalized.filter).toMatchObject({
      auxiliaryTags: ["cat"],
      excludedAuxiliaryTags: ["plant"],
      ratings: [0],
      ratingComparison: "eq",
      colorLabels: [],
      unlabeledOnly: true,
    });
    expect(updateAssetQueryFilter(query, { ...query.filter, ratings: [0] }).filter.ratings).toEqual(
      [],
    );
  });

  it("normalizes paging without mutating the original query", () => {
    const query = createAssetQueryV1(7, 120);
    const normalized = normalizeAssetQueryV1({ ...query, page: 0, pageSize: 999 });

    expect(normalized).toMatchObject({ version: 1, libraryId: 7, page: 1, pageSize: 500 });
    expect(query.page).toBe(1);
    expect(query.pageSize).toBe(120);
  });

  it("keeps explicit selection ids unique and stable", () => {
    expect(stableAssetIds([8, 2, 8, 0, -1, 2])).toEqual([8, 2]);
  });

  it("describes query and selection scopes distinctly", () => {
    const query = createAssetQueryV1(3);
    expect(describeAssetScopeV1({ kind: "query", query }, 42)).toEqual({
      kind: "query",
      label: "当前查询",
      count: 42,
      isExplicitSelection: false,
    });
    expect(describeAssetScopeV1({ kind: "selection", query, assetIds: [9, 4] }, 42)).toMatchObject({
      kind: "selection",
      label: "已选择 2 张",
      count: 2,
      isExplicitSelection: true,
    });
  });

  it("converts legacy source and virtual roots into one query contract", () => {
    const source = assetQueryFromV1(createAssetQueryV1(7));
    expect(source).toMatchObject({
      version: 2,
      root: { kind: "source", libraryId: 7 },
      includeDescendants: true,
      filter: { favoriteOnly: false, collectionId: null },
    });

    const favorite = assetQueryFromV1({
      ...createAssetQueryV1(7),
      filter: { ...createAssetQueryV1(7).filter, favoriteOnly: true },
    });
    expect(favorite.root).toEqual({ kind: "favorites" });

    const collection = assetQueryFromV1({
      ...createAssetQueryV1(7),
      filter: { ...createAssetQueryV1(7).filter, collectionId: 12 },
    });
    expect(collection.root).toEqual({ kind: "collection", collectionId: 12 });

    expect(assetQueryFromV1(createAssetQueryV1(null)).root).toEqual({ kind: "all" });
  });

  it("defaults missing legacy capture filters and preserves canonical metadata keys", () => {
    const query = createAssetQueryV1(7);
    const legacy = assetQueryFromV1({
      ...query,
      filter: { ...query.filter, captureMetadata: undefined },
    });
    expect(legacy.filter.captureMetadata).toEqual(emptyAssetFilter.captureMetadata);

    const selected = assetQueryFromV1({
      ...query,
      filter: {
        ...query.filter,
        captureMetadata: {
          ...emptyAssetFilter.captureMetadata!,
          focalLength: ["35", "50"],
          shutter: ["0.008"],
          iso: ["800"],
        },
      },
    });
    expect(selected.filter.captureMetadata).toMatchObject({
      focalLength: ["35", "50"],
      shutter: ["0.008"],
      iso: ["800"],
    });
  });

  it("validates and preserves the independent color-sort parameter", () => {
    const query = {
      ...createAssetQueryV1(7),
      sort: "color_area" as const,
      sortColor: "blue" as const,
    };
    expect(assetQueryFromV1(query)).toMatchObject({ sort: "color_area", sortColor: "blue" });
    expect(updateAssetQueryPage(query, 3).sortColor).toBe("blue");
    expect(updateAssetQuerySort(query, "color_saturation").sortColor).toBe("blue");
    expect(normalizeAssetQueryV1({ ...query, sortColor: undefined }).sortColor).toBe("red");

    const invalid = normalizeAssetQueryV1({
      ...query,
      sortColor: "teal" as never,
    });
    expect(invalid.sortColor).toBe("red");
    expect(
      normalizeAssetQueryV1({ ...query, sort: "brightness", sortColor: undefined }).sortColor,
    ).toBeUndefined();
  });

  it("keeps source and virtual browse roots mutually exclusive", () => {
    const source = createAssetQueryV1(7);
    const favorites = updateAssetQueryBrowseRoot(source, { kind: "favorites" });
    expect(favorites).toMatchObject({
      libraryId: null,
      filter: { favoriteOnly: true, collectionId: null },
    });

    const collection = updateAssetQueryBrowseRoot(favorites, {
      kind: "collection",
      collectionId: 12,
    });
    expect(collection).toMatchObject({
      libraryId: null,
      filter: { favoriteOnly: false, collectionId: 12 },
    });

    const nextSource = updateAssetQueryBrowseRoot(collection, { kind: "source", libraryId: 9 });
    expect(nextSource).toMatchObject({
      libraryId: 9,
      filter: { favoriteOnly: false, collectionId: null },
    });

    const stale = normalizeAssetQueryV1({
      ...createAssetQueryV1(null),
      filter: { ...source.filter, favoriteOnly: true, collectionId: 12 },
    });
    expect(stale.filter).toMatchObject({ favoriteOnly: false, collectionId: 12 });
  });

  it("preserves the active browse root while changing ordinary filters", () => {
    const favorites = updateAssetQueryBrowseRoot(createAssetQueryV1(7), { kind: "favorites" });
    const cleared = updateAssetQueryFilter(favorites, { ...emptyAssetFilter });

    expect(cleared).toMatchObject({
      libraryId: null,
      filter: { favoriteOnly: true, collectionId: null },
    });
  });
});
