import { createAssetQueryV1, normalizeAssetQueryV1 } from "./query";
import { emptyAssetFilter, type AssetFilter, type AssetQueryV1 } from "./types";

const STORAGE_KEY = "photo-organizer-saved-filters-v1";

export interface SavedFilter {
  catalogId: string;
  name: string;
  filter: AssetFilter;
  sort: AssetQueryV1["sort"];
  sortColor: AssetQueryV1["sortColor"];
  direction: AssetQueryV1["direction"];
}

export function savedFilterFromQuery(catalogId: string, name: string, query: AssetQueryV1): SavedFilter {
  return {
    catalogId,
    name: name.trim(),
    filter: { ...query.filter, favoriteOnly: false, collectionId: null },
    sort: query.sort,
    sortColor: query.sortColor,
    direction: query.direction,
  };
}

export function readSavedFilters(): SavedFilter[] {
  try {
    const parsed: unknown = JSON.parse(window.localStorage.getItem(STORAGE_KEY) ?? "[]");
    if (!Array.isArray(parsed)) return [];
    return parsed.flatMap((item: Partial<SavedFilter>) => {
      if (!item || typeof item.catalogId !== "string" || typeof item.name !== "string" ||
        !item.name.trim() || !item.filter || !item.sort || !item.direction) return [];
      const query = normalizeAssetQueryV1({
        ...createAssetQueryV1(),
        filter: { ...emptyAssetFilter, ...item.filter, favoriteOnly: false, collectionId: null },
        sort: item.sort, sortColor: item.sortColor, direction: item.direction,
      });
      return [savedFilterFromQuery(item.catalogId, item.name, query)];
    });
  } catch {
    return [];
  }
}

export function writeSavedFilters(filters: SavedFilter[]): boolean {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(filters));
    return true;
  } catch {
    return false;
  }
}

export function applySavedFilter(query: AssetQueryV1, saved: SavedFilter): AssetQueryV1 {
  return normalizeAssetQueryV1({
    ...query,
    filter: {
      ...saved.filter,
      favoriteOnly: query.filter.favoriteOnly,
      collectionId: query.filter.collectionId,
    },
    sort: saved.sort,
    sortColor: saved.sortColor,
    direction: saved.direction,
    page: 1,
  });
}
