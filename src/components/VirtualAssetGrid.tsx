import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

import { assetCardContextFor } from "../assetCardContext";
import { requestAssetPage } from "../assetPageRequests";
import type {
  AssetListItem,
  AssetPage,
  AssetQuery,
  AssetQueryV1,
  ManualColorLabel,
} from "../types";
import { AssetCard } from "./AssetCard";
import { gridThumbnailProfileForColumns } from "./thumbnailSource";
import "./virtualAssetGrid.css";

const GRID_PADDING = 10;
const GRID_GAP = 10;
const CARD_BODY_HEIGHT = 46;
const OVERSCAN_ROWS = 2;
const PAGE_CACHE_LIMIT = 5;

export type GridSelectionModifiers = {
  ctrlKey?: boolean;
  metaKey?: boolean;
  shiftKey?: boolean;
  resultIndex?: number;
};

type VirtualAssetGridProps = {
  query: AssetQuery;
  queryV1: AssetQueryV1;
  queryKey: string;
  refreshKey: number;
  pageSize: number;
  total: number;
  scrollToIndex?: number | null;
  onScrollToIndexApplied?: () => void;
  initialAssets: AssetListItem[];
  gridColumns: number;
  active: AssetListItem | null;
  activeAssetId: number | null;
  selectedAssetIds: number[];
  assetOverrides?: ReadonlyMap<number, Partial<AssetListItem>>;
  favoriteAssetIds: Set<number>;
  onStartAssetDrag: (asset: AssetListItem, event: React.PointerEvent<HTMLButtonElement>) => void;
  onSelect: (asset: AssetListItem, modifiers?: GridSelectionModifiers) => void;
  onToggleSelection: (asset: AssetListItem, modifiers?: GridSelectionModifiers) => void;
  onOpen: (asset: AssetListItem, resultIndex: number) => void;
  onAssetContextMenu?: (asset: AssetListItem, event: React.MouseEvent<HTMLElement>) => void;
  onClearSelection: () => void;
  onUpdateRating: (assetId: number, rating: number) => void;
  onUpdateColorLabel: (assetId: number, colorLabel: ManualColorLabel | null) => void;
  onToggleFavorite: (assetId: number) => void;
  onError: (message: string) => void;
};

type CachedPage = AssetPage & { lastUsed: number };
type PageCacheSnapshot = { key: string; pages: Map<number, CachedPage> };
type GridLayout = {
  columns: number;
  cardWidth: number;
  cardHeight: number;
  rowPitch: number;
};
type ViewportSnapshot = {
  scrollTop: number;
  clientHeight: number;
  contentWidth: number;
  hidden: boolean;
};

function columnsForWidth(width: number, requestedColumns: number) {
  if (width <= 0) return Math.max(1, requestedColumns);
  const requested = Math.max(1, Math.floor(requestedColumns));
  if (width > 680) return requested;
  const requestedTileWidth = (width - GRID_GAP * (requested - 1)) / requested;
  const minimumTileWidth = Math.min(width, Math.max(112, requestedTileWidth));
  return Math.max(1, Math.floor((width + GRID_GAP) / (minimumTileWidth + GRID_GAP)));
}

function layoutFor(width: number, requestedColumns: number): GridLayout {
  const columns = columnsForWidth(width, requestedColumns);
  const cardWidth = Math.max(1, (width - GRID_GAP * (columns - 1)) / columns);
  const cardHeight = cardWidth * 0.75 + CARD_BODY_HEIGHT + 2;
  return { columns, cardWidth, cardHeight, rowPitch: cardHeight + GRID_GAP };
}

function pageForIndex(index: number, pageSize: number) {
  return Math.floor(index / pageSize) + 1;
}

export function VirtualAssetGrid({
  query,
  queryV1,
  queryKey,
  refreshKey,
  pageSize,
  total,
  scrollToIndex = null,
  onScrollToIndexApplied,
  initialAssets,
  gridColumns,
  active,
  activeAssetId,
  selectedAssetIds,
  assetOverrides,
  favoriteAssetIds,
  onStartAssetDrag,
  onSelect,
  onToggleSelection,
  onOpen,
  onAssetContextMenu,
  onClearSelection,
  onUpdateRating,
  onUpdateColorLabel,
  onToggleFavorite,
  onError,
}: VirtualAssetGridProps) {
  const gridRef = useRef<HTMLElement | null>(null);
  const cacheKey = `${refreshKey}:${queryKey}`;
  const currentCacheKeyRef = useRef(cacheKey);
  const cacheRef = useRef<PageCacheSnapshot>({ key: cacheKey, pages: new Map() });
  const inFlightRef = useRef(new Map<string, Promise<void>>());
  const currentNeededPagesRef = useRef(new Set<number>());
  const currentCenterPageRef = useRef(1);
  const mountedRef = useRef(false);
  const cacheClockRef = useRef(0);
  const lastViewportRef = useRef<ViewportSnapshot>({
    scrollTop: 0,
    clientHeight: 0,
    contentWidth: 0,
    hidden: false,
  });
  const layoutRef = useRef<GridLayout | null>(null);
  const previousScrollTopRef = useRef(0);
  const [cacheSnapshot, setCacheSnapshot] = useState<PageCacheSnapshot>(() => ({
    key: cacheKey,
    pages: new Map(),
  }));
  const [viewport, setViewport] = useState<ViewportSnapshot>({
    scrollTop: 0,
    clientHeight: 0,
    contentWidth: 0,
    hidden: false,
  });
  const selectedAssetIdSet = useMemo(() => new Set(selectedAssetIds), [selectedAssetIds]);
  const contentWidth = Math.max(0, viewport.contentWidth);
  const layout = layoutFor(contentWidth, gridColumns);
  const thumbnailProfile = gridThumbnailProfileForColumns(layout.columns);
  const totalRows = Math.ceil(Math.max(0, total) / layout.columns);
  const rowStart =
    viewport.clientHeight > 0
      ? Math.max(0, Math.floor(Math.max(0, viewport.scrollTop - GRID_PADDING) / layout.rowPitch))
      : 0;
  const rowEnd =
    viewport.clientHeight > 0
      ? Math.min(
          totalRows,
          Math.max(
            rowStart + 1,
            Math.ceil((viewport.scrollTop + viewport.clientHeight) / layout.rowPitch),
          ),
        )
      : 0;
  const firstRow = Math.max(0, rowStart - OVERSCAN_ROWS);
  const lastRow = Math.min(totalRows, rowEnd + OVERSCAN_ROWS);
  const firstIndex = firstRow * layout.columns;
  const endIndex = Math.min(total, lastRow * layout.columns);
  const visibleFirstIndex = rowStart * layout.columns;
  const visibleEndIndex = Math.min(total, Math.max(rowStart + 1, rowEnd) * layout.columns);
  const firstPage = firstIndex < endIndex ? pageForIndex(firstIndex, pageSize) : 1;
  const lastPage = firstIndex < endIndex ? pageForIndex(endIndex - 1, pageSize) : 0;
  const visibleFirstPage =
    visibleFirstIndex < visibleEndIndex ? pageForIndex(visibleFirstIndex, pageSize) : 1;
  const visibleLastPage =
    visibleFirstIndex < visibleEndIndex ? pageForIndex(visibleEndIndex - 1, pageSize) : 0;
  const totalPages = Math.ceil(Math.max(0, total) / pageSize);

  const pruneCache = useCallback(
    (cache: Map<number, CachedPage>, centerPage: number, keepPages: Set<number>) => {
      if (cache.size <= PAGE_CACHE_LIMIT) return;
      const candidates = Array.from(cache.entries())
        .filter(([page]) => !keepPages.has(page))
        .sort(
          ([leftPage, left], [rightPage, right]) =>
            Math.abs(rightPage - centerPage) - Math.abs(leftPage - centerPage) ||
            left.lastUsed - right.lastUsed,
        );
      while (cache.size > PAGE_CACHE_LIMIT && candidates.length > 0) {
        const [page] = candidates.shift() ?? [];
        if (page !== undefined) cache.delete(page);
      }
    },
    [],
  );

  const loadPage = useCallback(
    (page: number, priority: number) => {
      const currentPages =
        cacheRef.current.key === cacheKey ? cacheRef.current.pages : new Map<number, CachedPage>();
      if (
        page < 1 ||
        page > totalPages ||
        currentPages.has(page) ||
        (page === 1 && initialAssets.length > 0)
      )
        return;
      const requestKey = `${cacheKey}:${page}`;
      const existing = inFlightRef.current.get(requestKey);
      if (existing) return;

      const request = requestAssetPage(
        { ...queryV1, page, pageSize },
        priority,
        refreshKey,
        () => mountedRef.current && currentNeededPagesRef.current.has(page),
      )
        .then((result) => {
          if (
            !mountedRef.current ||
            currentCacheKeyRef.current !== cacheKey ||
            result.page !== page
          )
            return;
          const latestPages =
            cacheRef.current.key === cacheKey
              ? cacheRef.current.pages
              : new Map<number, CachedPage>();
          cacheClockRef.current += 1;
          const nextPages = new Map(latestPages);
          nextPages.delete(page);
          nextPages.set(page, { ...result, lastUsed: cacheClockRef.current });
          pruneCache(nextPages, currentCenterPageRef.current, currentNeededPagesRef.current);
          cacheRef.current = { key: cacheKey, pages: nextPages };
          setCacheSnapshot({ key: cacheKey, pages: nextPages });
        })
        .catch((reason: unknown) => {
          if (!mountedRef.current || currentCacheKeyRef.current !== cacheKey) return;
          if (reason instanceof Error && reason.message === "stale asset page request") return;
          onError(reason instanceof Error ? reason.message : String(reason));
        })
        .finally(() => {
          if (inFlightRef.current.get(requestKey) === request) {
            inFlightRef.current.delete(requestKey);
          }
        });
      inFlightRef.current.set(requestKey, request);
    },
    [
      cacheKey,
      initialAssets.length,
      onError,
      pageSize,
      pruneCache,
      queryV1,
      refreshKey,
      totalPages,
    ],
  );

  useEffect(() => {
    mountedRef.current = true;
    const inFlight = inFlightRef.current;
    return () => {
      mountedRef.current = false;
      inFlight.clear();
    };
  }, []);

  useEffect(() => {
    const grid = gridRef.current;
    const scrollHost = grid?.closest<HTMLElement>(".grid-workspace-results");
    if (!grid || !scrollHost) return undefined;
    let frame = 0;
    const measure = () => {
      const clientHeight = scrollHost.clientHeight;
      const measuredContentWidth = Math.max(0, scrollHost.clientWidth - GRID_PADDING * 2);
      const contentWidth =
        clientHeight <= 0 || measuredContentWidth <= 0
          ? lastViewportRef.current.contentWidth
          : measuredContentWidth;
      const hidden = Boolean(scrollHost.hidden || scrollHost.closest<HTMLElement>("[hidden]"));
      const next = { scrollTop: scrollHost.scrollTop, clientHeight, contentWidth, hidden };
      const previousLayout = layoutRef.current;
      const nextLayout = layoutFor(contentWidth, gridColumns);
      if (clientHeight <= 0 || contentWidth <= 0) {
        lastViewportRef.current = next;
        setViewport((current) =>
          current.clientHeight === 0 &&
          current.contentWidth === contentWidth &&
          current.hidden === hidden
            ? current
            : next,
        );
        return;
      }
      if (
        clientHeight > 0 &&
        previousLayout &&
        (previousLayout.columns !== nextLayout.columns ||
          Math.abs(previousLayout.rowPitch - nextLayout.rowPitch) > 1)
      ) {
        const firstVisibleIndex =
          Math.floor(Math.max(0, scrollHost.scrollTop - GRID_PADDING) / previousLayout.rowPitch) *
          previousLayout.columns;
        const nextScrollTop =
          GRID_PADDING + Math.floor(firstVisibleIndex / nextLayout.columns) * nextLayout.rowPitch;
        scrollHost.scrollTop = nextScrollTop;
        next.scrollTop = nextScrollTop;
      }
      layoutRef.current = nextLayout;
      lastViewportRef.current = next;
      setViewport((current) =>
        current.scrollTop === next.scrollTop &&
        current.clientHeight === next.clientHeight &&
        current.contentWidth === next.contentWidth &&
        current.hidden === next.hidden
          ? current
          : next,
      );
    };
    const scheduleMeasure = () => {
      if (frame) return;
      frame = window.requestAnimationFrame(() => {
        frame = 0;
        measure();
      });
    };
    measure();
    scrollHost.addEventListener("scroll", scheduleMeasure, { passive: true });
    const resizeObserver =
      typeof ResizeObserver === "undefined" ? null : new ResizeObserver(scheduleMeasure);
    resizeObserver?.observe(scrollHost);
    const visibilityObserver =
      typeof MutationObserver === "undefined" ? null : new MutationObserver(scheduleMeasure);
    let ancestor = scrollHost.parentElement;
    while (ancestor) {
      visibilityObserver?.observe(ancestor, {
        attributes: true,
        attributeFilter: ["hidden"],
      });
      ancestor = ancestor.parentElement;
    }
    window.addEventListener("resize", scheduleMeasure);
    return () => {
      if (frame) window.cancelAnimationFrame(frame);
      scrollHost.removeEventListener("scroll", scheduleMeasure);
      resizeObserver?.disconnect();
      visibilityObserver?.disconnect();
      window.removeEventListener("resize", scheduleMeasure);
    };
  }, [gridColumns, queryKey, refreshKey]);

  useLayoutEffect(() => {
    currentCacheKeyRef.current = cacheKey;
    currentNeededPagesRef.current = new Set();
  }, [cacheKey]);

  useEffect(() => {
    if (viewport.clientHeight <= 0 || total <= 0 || lastPage < firstPage) return;
    const neededPages = new Set<number>();
    const visiblePages = new Set<number>();
    for (let page = firstPage; page <= lastPage; page += 1) neededPages.add(page);
    for (let page = visibleFirstPage; page <= visibleLastPage; page += 1) visiblePages.add(page);
    const centerPage = Math.floor((visibleFirstPage + visibleLastPage) / 2) || firstPage;
    const priorityPages = [
      ...Array.from(visiblePages).sort(
        (a, b) => Math.abs(a - centerPage) - Math.abs(b - centerPage),
      ),
      ...Array.from(neededPages)
        .filter((page) => !visiblePages.has(page))
        .sort((a, b) => Math.abs(a - centerPage) - Math.abs(b - centerPage)),
    ];
    const direction = viewport.scrollTop >= previousScrollTopRef.current ? 1 : -1;
    previousScrollTopRef.current = viewport.scrollTop;
    const backgroundPage = direction > 0 ? lastPage + 1 : firstPage - 1;
    if (backgroundPage >= 1 && backgroundPage <= totalPages) neededPages.add(backgroundPage);
    currentNeededPagesRef.current = neededPages;
    currentCenterPageRef.current = centerPage;
    for (const page of neededPages) {
      const cachedPage = cacheSnapshot.key === cacheKey ? cacheSnapshot.pages.get(page) : undefined;
      if (cachedPage) {
        cacheClockRef.current += 1;
        cachedPage.lastUsed = cacheClockRef.current;
      }
    }
    for (const page of priorityPages) {
      loadPage(page, visiblePages.has(page) ? 0 : 1);
    }

    if (backgroundPage >= 1 && backgroundPage <= totalPages) {
      loadPage(backgroundPage, 2);
    }
  }, [
    cacheKey,
    cacheSnapshot,
    endIndex,
    firstPage,
    lastPage,
    loadPage,
    total,
    totalPages,
    viewport.clientHeight,
    viewport.scrollTop,
    visibleFirstPage,
    visibleLastPage,
  ]);

  useEffect(() => {
    if (scrollToIndex === null || viewport.clientHeight <= 0 || total <= 0) return;
    const scrollHost = gridRef.current?.closest<HTMLElement>(".grid-workspace-results");
    if (!scrollHost) return;
    const row = Math.floor(Math.max(0, Math.min(total - 1, scrollToIndex)) / layout.columns);
    const desiredTop = GRID_PADDING + row * layout.rowPitch - viewport.clientHeight / 2;
    scrollHost.scrollTop = Math.max(0, Math.min(scrollHost.scrollHeight, desiredTop));
    lastViewportRef.current = { ...viewport, scrollTop: scrollHost.scrollTop };
    setViewport((current) => ({ ...current, scrollTop: scrollHost.scrollTop }));
    onScrollToIndexApplied?.();
  }, [layout.columns, layout.rowPitch, onScrollToIndexApplied, scrollToIndex, total, viewport]);

  const renderedIndices = useMemo(() => {
    if (viewport.clientHeight <= 0 || total <= 0 || endIndex <= firstIndex) return [];
    return Array.from({ length: endIndex - firstIndex }, (_, offset) => firstIndex + offset);
  }, [endIndex, firstIndex, total, viewport.clientHeight]);

  const fallbackIndices =
    viewport.clientHeight <= 0 && !viewport.hidden
      ? Array.from({ length: Math.min(total, pageSize) }, (_, index) => index)
      : [];
  const indicesToRender = renderedIndices.length > 0 ? renderedIndices : fallbackIndices;
  const visiblePages = useMemo(() => {
    const pages =
      cacheSnapshot.key === cacheKey ? new Map(cacheSnapshot.pages) : new Map<number, CachedPage>();
    if (initialAssets.length > 0) {
      pages.set(1, {
        items: initialAssets.slice(0, pageSize),
        total,
        page: 1,
        pageSize,
        lastUsed: 0,
      });
    }
    return pages;
  }, [cacheKey, cacheSnapshot, initialAssets, pageSize, total]);

  const itemsByIndex = useMemo(() => {
    const items = new Map<number, AssetListItem>();
    for (const index of indicesToRender) {
      const pageNumber = pageForIndex(index, pageSize);
      const page = visiblePages.get(pageNumber);
      if (!page) continue;
      const asset = page.items[index - (pageNumber - 1) * pageSize];
      if (!asset) continue;
      items.set(index, { ...asset, ...(assetOverrides?.get(asset.id) ?? {}) });
    }
    return items;
  }, [assetOverrides, indicesToRender, pageSize, visiblePages]);

  const spacerHeight =
    totalRows > 0
      ? GRID_PADDING * 2 + totalRows * layout.cardHeight + (totalRows - 1) * GRID_GAP
      : 0;
  const windowTop = GRID_PADDING + firstRow * layout.rowPitch;

  return (
    <section
      ref={gridRef}
      className="virtual-asset-grid"
      aria-label="图片网格"
      style={
        {
          height: spacerHeight,
          "--virtual-grid-columns": layout.columns,
          "--virtual-card-height": `${layout.cardHeight}px`,
          "--virtual-grid-gap": `${GRID_GAP}px`,
        } as React.CSSProperties
      }
      onClick={(event) => {
        if (event.target === event.currentTarget) onClearSelection();
      }}
    >
      <div
        className="virtual-asset-grid-window"
        role="list"
        style={{ top: windowTop, left: GRID_PADDING, right: GRID_PADDING }}
      >
        {indicesToRender.map((index) => {
          const asset = itemsByIndex.get(index);
          if (!asset) {
            return (
              <div
                key={`placeholder-${index}`}
                className="virtual-asset-grid-placeholder"
                data-result-index={index}
                aria-hidden="true"
              >
                <span />
              </div>
            );
          }
          return (
            <div className="virtual-asset-grid-card-slot" key={asset.id} data-result-index={index}>
              <AssetCard
                asset={asset}
                context={assetCardContextFor(asset, query)}
                thumbnailProfile={thumbnailProfile}
                active={active?.id === asset.id || activeAssetId === asset.id}
                selected={selectedAssetIdSet.has(asset.id)}
                onStartDrag={onStartAssetDrag}
                onSelect={(selectedAsset, modifiers) =>
                  onSelect(selectedAsset, { ...modifiers, resultIndex: index })
                }
                onToggleSelection={(selectedAsset, modifiers) =>
                  onToggleSelection(selectedAsset, { ...modifiers, resultIndex: index })
                }
                onOpen={(openedAsset) => onOpen(openedAsset, index)}
                onAssetContextMenu={onAssetContextMenu}
                onUpdateRating={onUpdateRating}
                onUpdateColorLabel={onUpdateColorLabel}
                favorite={favoriteAssetIds.has(asset.id)}
                onToggleFavorite={onToggleFavorite}
              />
            </div>
          );
        })}
      </div>
    </section>
  );
}
