import {
  emptyAssetFilter,
  isSortColor,
  normalizeCaptureMetadataFilter,
  type AssetFilter,
  type AssetQuery,
  type AssetQueryRoot,
  type AssetQueryV1,
  type AssetScopeDescription,
  type AssetScopeInputV1,
  type SortDirection,
  type SortField,
} from "./types";

export const DEFAULT_ASSET_PAGE_SIZE = 120;

export function assetQueryFromV1(query: AssetQueryV1): AssetQuery {
  const normalized = normalizeAssetQueryV1(query);
  const { favoriteOnly, collectionId } = normalized.filter;
  const root =
    collectionId !== null
      ? { kind: "collection" as const, collectionId }
      : favoriteOnly
        ? { kind: "favorites" as const }
        : normalized.libraryId === null
          ? { kind: "all" as const }
          : { kind: "source" as const, libraryId: normalized.libraryId };
  return {
    version: 2,
    root,
    includeDescendants: true,
    filter: {
      ...normalized.filter,
      favoriteOnly: false,
      collectionId: null,
    },
    sort: normalized.sort,
    sortColor: normalized.sortColor,
    direction: normalized.direction,
    page: normalized.page,
    pageSize: normalized.pageSize,
  };
}

export function createAssetQueryV1(
  libraryId: number | null = null,
  pageSize = DEFAULT_ASSET_PAGE_SIZE,
): AssetQueryV1 {
  return {
    version: 1,
    libraryId,
    filter: { ...emptyAssetFilter },
    sort: "capture_time",
    direction: "desc",
    page: 1,
    pageSize,
  };
}

export function normalizeAssetQueryV1(query: AssetQueryV1): AssetQueryV1 {
  const filter = normalizeAssetQueryFilterRoot(query.filter);
  return {
    ...query,
    version: 1,
    sortColor: isSortColor(query.sortColor)
      ? query.sortColor
      : query.sort === "color_saturation" || query.sort === "color_area"
        ? "red"
        : undefined,
    page: Math.max(1, Math.floor(query.page) || 1),
    pageSize: Math.min(500, Math.max(1, Math.floor(query.pageSize) || DEFAULT_ASSET_PAGE_SIZE)),
    filter,
  };
}

function normalizeAssetQueryFilterRoot(filter: AssetFilter): AssetFilter {
  const excludedAuxiliaryTags = [...new Set(filter.excludedAuxiliaryTags ?? [])];
  const validRatings = filter.ratings.filter(
    (rating) => Number.isInteger(rating) && rating >= 0 && rating <= 5,
  );
  const rating = validRatings.length ? Math.max(...validRatings) : null;
  const ratings =
    rating === null || (rating === 0 && (filter.ratingComparison ?? "gte") === "gte")
      ? []
      : [rating];
  const normalizedFilter = {
    ...filter,
    auxiliaryTags: [...new Set(filter.auxiliaryTags)].filter(
      (tag) => !excludedAuxiliaryTags.includes(tag),
    ),
    excludedAuxiliaryTags,
    ratings,
    ratingComparison:
      ratings[0] === 0 ? "eq" : ratings.length ? (filter.ratingComparison ?? "gte") : "gte",
    colorLabels: filter.unlabeledOnly ? [] : [...new Set(filter.colorLabels)],
    unlabeledOnly: filter.unlabeledOnly === true,
    captureMetadata: normalizeCaptureMetadataFilter(filter.captureMetadata),
  };
  if (filter.collectionId !== null) {
    return { ...normalizedFilter, favoriteOnly: false };
  }
  if (filter.favoriteOnly) {
    return { ...normalizedFilter, collectionId: null };
  }
  return { ...normalizedFilter, favoriteOnly: false, collectionId: null };
}

export function updateAssetQueryFilter(query: AssetQueryV1, filter: AssetFilter): AssetQueryV1 {
  const root: AssetQueryRoot =
    query.filter.collectionId !== null
      ? { kind: "collection", collectionId: query.filter.collectionId }
      : query.filter.favoriteOnly
        ? { kind: "favorites" }
        : query.libraryId === null
          ? { kind: "all" }
          : { kind: "source", libraryId: query.libraryId };
  return updateAssetQueryBrowseRoot({ ...query, filter }, root);
}

export function updateAssetQueryLibrary(
  query: AssetQueryV1,
  libraryId: number | null,
): AssetQueryV1 {
  return normalizeAssetQueryV1({
    ...query,
    libraryId,
    filter:
      libraryId === null
        ? query.filter
        : { ...query.filter, favoriteOnly: false, collectionId: null },
    page: 1,
  });
}

/**
 * Update the browse root as one operation. V1 keeps the legacy fields for
 * compatibility, but only one physical or virtual root may be active at once.
 */
export function updateAssetQueryBrowseRoot(
  query: AssetQueryV1,
  root: AssetQueryRoot,
): AssetQueryV1 {
  return normalizeAssetQueryV1({
    ...query,
    libraryId: root.kind === "source" ? root.libraryId : null,
    filter: {
      ...query.filter,
      favoriteOnly: root.kind === "favorites",
      collectionId: root.kind === "collection" ? root.collectionId : null,
    },
    page: 1,
  });
}

export function updateAssetQuerySort(
  query: AssetQueryV1,
  sort: SortField,
  direction?: SortDirection,
): AssetQueryV1 {
  return normalizeAssetQueryV1({
    ...query,
    sort,
    direction: direction ?? query.direction,
    page: 1,
  });
}

export function updateAssetQueryPage(query: AssetQueryV1, page: number): AssetQueryV1 {
  return normalizeAssetQueryV1({ ...query, page });
}

export function describeAssetScopeV1(
  scope: AssetScopeInputV1,
  queryCount: number,
): AssetScopeDescription {
  if (scope.kind === "selection") {
    return {
      kind: scope.kind,
      label: `已选择 ${scope.assetIds.length} 张`,
      count: scope.assetIds.length,
      isExplicitSelection: true,
    };
  }
  return {
    kind: scope.kind,
    label: "当前查询",
    count: queryCount,
    isExplicitSelection: false,
  };
}

export function stableAssetIds(assetIds: number[]): number[] {
  return [...new Set(assetIds)].filter((id) => Number.isSafeInteger(id) && id > 0);
}
