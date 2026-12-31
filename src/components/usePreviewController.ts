import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

import { fetchPreview } from "../api";
import type { AssetListItem } from "../types";
import { formatZoomPercent, smoothZoomLevel } from "./previewZoom";
import type { NavigatorFrame, PreviewNavigatorProps } from "./PreviewNavigator";
import { requestThumbnail } from "./thumbnailSource";

const PREVIEW_TIMEOUT_MS = 15_000;
const PREVIEW_PREFETCH_DELAY_MS = 300;
const MAX_ORIGINAL_CACHE_ENTRIES = 3;
const MAX_ORIGINAL_CACHE_BYTES = 96 * 1024 * 1024;
const MAX_ORIGINAL_PREFETCH_FILE_BYTES = 12 * 1024 * 1024;
const MAX_ORIGINAL_PREFETCH_DECODED_BYTES = 32 * 1024 * 1024;
const MAX_ORIGINAL_LOADS = 2;

type CachedOriginal = {
  version: string;
  source: string;
  estimatedBytes: number;
};

type OriginalQueueItem = {
  requestKey: string;
  target: AssetListItem;
  version: string;
  priority: "current" | "prefetch";
  promise: Promise<string>;
  resolve: (source: string) => void;
  reject: (reason: unknown) => void;
};

async function decodePreviewSource(source: string) {
  if (typeof Image === "undefined") return null;
  const image = new Image();
  if (typeof image.decode !== "function") return null;
  image.decoding = "async";
  image.src = source;
  await image.decode();
  return { width: image.naturalWidth, height: image.naturalHeight };
}

function previewAssetVersion(asset: AssetListItem) {
  return `${asset.absolutePath}\u0000${asset.fileSize}\u0000${asset.modifiedAt}`;
}

function calculateFitScale(
  rect: { width: number; height: number } | null,
  size: { width: number; height: number },
) {
  if (
    !rect ||
    !Number.isFinite(rect.width) ||
    !Number.isFinite(rect.height) ||
    rect.width <= 0 ||
    rect.height <= 0 ||
    !Number.isFinite(size.width) ||
    !Number.isFinite(size.height) ||
    size.width <= 0 ||
    size.height <= 0
  ) {
    return null;
  }
  return Math.max(
    0.05,
    Math.min(1, (rect.width - 32) / size.width, (rect.height - 32) / size.height),
  );
}

export interface PreviewController {
  asset: AssetListItem | null;
  assetVersionKey: string;
  stageRef: React.RefObject<HTMLDivElement | null>;
  thumbnailSource: string | null;
  screenSource: string | null;
  originalSource: string | null;
  displaySource: string | null;
  loadState: "loading" | "loaded" | "error";
  originalState: "idle" | "loading" | "loaded" | "error";
  naturalSize: { width: number; height: number };
  fitScale: number;
  displayScale: number;
  zoom: number | "fit";
  offset: { x: number; y: number };
  dragging: boolean;
  zoomLabel: string;
  navigatorFrame: NavigatorFrame;
  navigator: PreviewNavigatorProps | null;
  onImageLoad: (size: { width: number; height: number }) => void;
  onWheel: (event: React.WheelEvent<HTMLDivElement>) => void;
  onPointerDown: (event: React.PointerEvent<HTMLDivElement>) => void;
  onPointerMove: (event: React.PointerEvent<HTMLDivElement>) => void;
  onPointerUp: (event: React.PointerEvent<HTMLDivElement>) => void;
  onPointerCancel: () => void;
  onDoubleClick: (event: React.MouseEvent<HTMLDivElement>) => void;
  retryScreenPreview: () => void;
  onScreenError: () => void;
  onOriginalError: (failedAssetId: number, failedVersion: string, failedSource: string) => void;
  retryOriginalPreview: () => void;
}

export function usePreviewController(
  asset: AssetListItem | null,
  active: boolean,
  prefetchAssets: AssetListItem[] = [],
): PreviewController {
  const stageRef = useRef<HTMLDivElement | null>(null);
  const [thumbnailSource, setThumbnailSource] = useState<string | null>(null);
  const [screenSource, setScreenSource] = useState<string | null>(null);
  const [originalSource, setOriginalSource] = useState<string | null>(null);
  const [loadState, setLoadState] = useState<"loading" | "loaded" | "error">("loading");
  const [originalState, setOriginalState] = useState<"idle" | "loading" | "loaded" | "error">(
    "idle",
  );
  const [naturalSize, setNaturalSize] = useState({ width: 1, height: 1 });
  const [stageSize, setStageSize] = useState({ width: 0, height: 0 });
  const [fitScale, setFitScale] = useState(1);
  const [zoom, setZoom] = useState<number | "fit">("fit");
  const [offset, setOffset] = useState({ x: 0, y: 0 });
  const [dragging, setDragging] = useState(false);
  const [dragStart, setDragStart] = useState({ x: 0, y: 0 });
  const generation = useRef(0);
  const originalAttempt = useRef(0);
  const originalTimeout = useRef<number | null>(null);
  const zoomRef = useRef<number | "fit">(zoom);
  const assetRef = useRef<AssetListItem | null>(asset);
  const originalSourceRef = useRef<string | null>(originalSource);
  const currentAssetIdRef = useRef<number | null>(null);
  const originalCacheRef = useRef(new Map<number, CachedOriginal>());
  const originalCacheBytesRef = useRef(0);
  const originalInFlightRef = useRef(new Map<string, Promise<string>>());
  const originalQueueRef = useRef<OriginalQueueItem[]>([]);
  const originalActiveCountRef = useRef(0);
  const originalPrefetchActiveCountRef = useRef(0);
  const originalQueueProcessorRef = useRef<() => void>(() => undefined);
  const assetId = asset?.id ?? null;
  const assetWidth = asset?.width && asset.width > 0 ? asset.width : 1;
  const assetHeight = asset?.height && asset.height > 0 ? asset.height : 1;
  const assetVersionKey = asset ? previewAssetVersion(asset) : "";
  assetRef.current = asset;
  originalSourceRef.current = originalSource;
  currentAssetIdRef.current = assetId;
  zoomRef.current = zoom;

  const processOriginalQueue = useCallback(() => {
    while (originalActiveCountRef.current < MAX_ORIGINAL_LOADS && originalQueueRef.current.length) {
      let index = originalQueueRef.current.findIndex((item) => item.priority === "current");
      if (index < 0) {
        if (originalPrefetchActiveCountRef.current >= 1) return;
        index = 0;
      }
      const [item] = originalQueueRef.current.splice(index, 1);
      if (!item) continue;
      const isPrefetch = item.priority === "prefetch";
      originalActiveCountRef.current += 1;
      if (isPrefetch) originalPrefetchActiveCountRef.current += 1;

      void fetchPreview(item.target.id, "original")
        .then(async (source) => {
          if (originalInFlightRef.current.get(item.requestKey) !== item.promise) {
            item.resolve(source);
            return source;
          }
          const estimatedBytes = source.length * 2;
          if (estimatedBytes <= MAX_ORIGINAL_CACHE_BYTES) {
            const previous = originalCacheRef.current.get(item.target.id);
            if (previous) originalCacheBytesRef.current -= previous.estimatedBytes;
            originalCacheRef.current.delete(item.target.id);
            originalCacheRef.current.set(item.target.id, {
              version: item.version,
              source,
              estimatedBytes,
            });
            originalCacheBytesRef.current += estimatedBytes;

            while (
              originalCacheRef.current.size > MAX_ORIGINAL_CACHE_ENTRIES ||
              originalCacheBytesRef.current > MAX_ORIGINAL_CACHE_BYTES
            ) {
              const oldestId = Array.from(originalCacheRef.current.keys()).find(
                (id) => id !== currentAssetIdRef.current,
              );
              const idToRemove = oldestId ?? originalCacheRef.current.keys().next().value;
              if (idToRemove === undefined) break;
              const removed = originalCacheRef.current.get(idToRemove);
              if (removed) originalCacheBytesRef.current -= removed.estimatedBytes;
              originalCacheRef.current.delete(idToRemove);
            }
          }
          item.resolve(source);
          const decodedBytes = (item.target.width ?? 0) * (item.target.height ?? 0) * 4;
          if (
            isPrefetch &&
            currentAssetIdRef.current !== item.target.id &&
            (item.target.width ?? 0) > 1 &&
            (item.target.height ?? 0) > 1 &&
            decodedBytes <= MAX_ORIGINAL_PREFETCH_DECODED_BYTES
          ) {
            await decodePreviewSource(source).catch(() => null);
          }
          return source;
        })
        .catch(item.reject)
        .finally(() => {
          originalActiveCountRef.current -= 1;
          if (isPrefetch) originalPrefetchActiveCountRef.current -= 1;
          if (originalInFlightRef.current.get(item.requestKey) === item.promise) {
            originalInFlightRef.current.delete(item.requestKey);
          }
          originalQueueProcessorRef.current();
        });
    }
  }, []);
  originalQueueProcessorRef.current = processOriginalQueue;

  const removeQueuedOriginalsExcept = useCallback((requestKey: string | null) => {
    const remaining: OriginalQueueItem[] = [];
    for (const item of originalQueueRef.current) {
      if (item.requestKey === requestKey) {
        item.priority = "current";
        remaining.push(item);
        continue;
      }
      if (originalInFlightRef.current.get(item.requestKey) === item.promise) {
        originalInFlightRef.current.delete(item.requestKey);
      }
      item.reject(new Error("stale preview prefetch"));
    }
    originalQueueRef.current = remaining;
    originalQueueProcessorRef.current();
  }, []);

  const loadOriginalForAsset = useCallback(
    (target: AssetListItem, priority: "current" | "prefetch" = "current"): Promise<string> => {
      const version = previewAssetVersion(target);
      const cached = originalCacheRef.current.get(target.id);
      if (cached?.version === version) {
        originalCacheRef.current.delete(target.id);
        originalCacheRef.current.set(target.id, cached);
        return Promise.resolve(cached.source);
      }
      if (cached) {
        originalCacheRef.current.delete(target.id);
        originalCacheBytesRef.current -= cached.estimatedBytes;
      }

      const requestKey = `${target.id}:${version}`;
      const inFlight = originalInFlightRef.current.get(requestKey);
      if (inFlight) {
        const queued = originalQueueRef.current.find((item) => item.requestKey === requestKey);
        if (queued && priority === "current") {
          queued.priority = "current";
          processOriginalQueue();
        }
        return inFlight;
      }

      let resolveRequest!: (source: string) => void;
      let rejectRequest!: (reason: unknown) => void;
      const request = new Promise<string>((resolve, reject) => {
        resolveRequest = resolve;
        rejectRequest = reject;
      });
      originalInFlightRef.current.set(requestKey, request);
      originalQueueRef.current.push({
        requestKey,
        target,
        version,
        priority,
        promise: request,
        resolve: resolveRequest,
        reject: rejectRequest,
      });
      processOriginalQueue();
      return request;
    },
    [processOriginalQueue],
  );

  const requestOriginalForAsset = useCallback(
    (target: AssetListItem) => {
      const requestGeneration = generation.current;
      const requestAttempt = ++originalAttempt.current;
      if (originalTimeout.current !== null) window.clearTimeout(originalTimeout.current);
      setOriginalState("loading");
      const timeout = window.setTimeout(() => {
        if (originalTimeout.current === timeout) originalTimeout.current = null;
        if (
          generation.current === requestGeneration &&
          originalAttempt.current === requestAttempt
        ) {
          const requestKey = `${target.id}:${previewAssetVersion(target)}`;
          const queuedIndex = originalQueueRef.current.findIndex(
            (item) => item.requestKey === requestKey,
          );
          if (queuedIndex >= 0) {
            const [queued] = originalQueueRef.current.splice(queuedIndex, 1);
            queued?.reject(new Error("original preview timed out"));
          }
          originalInFlightRef.current.delete(requestKey);
          originalAttempt.current += 1;
          originalQueueProcessorRef.current();
          setOriginalState("error");
        }
      }, PREVIEW_TIMEOUT_MS);
      originalTimeout.current = timeout;
      let attemptedSource: string | null = null;

      void loadOriginalForAsset(target)
        .then(async (source) => {
          if (
            generation.current !== requestGeneration ||
            originalAttempt.current !== requestAttempt
          )
            return;
          attemptedSource = source;
          const decodedSize = await decodePreviewSource(source);
          if (
            generation.current !== requestGeneration ||
            originalAttempt.current !== requestAttempt
          )
            return;
          if (
            !((target.width ?? 0) > 1 && (target.height ?? 0) > 1) &&
            decodedSize &&
            Number.isFinite(decodedSize.width) &&
            Number.isFinite(decodedSize.height) &&
            decodedSize.width > 0 &&
            decodedSize.height > 0
          ) {
            const nextSize = { width: decodedSize.width, height: decodedSize.height };
            const rect = stageRef.current?.getBoundingClientRect() ?? null;
            const nextFitScale = calculateFitScale(rect, nextSize);
            setNaturalSize(nextSize);
            if (rect) setStageSize({ width: rect.width, height: rect.height });
            if (nextFitScale !== null) setFitScale(nextFitScale);
            if (zoomRef.current === "fit") setOffset({ x: 0, y: 0 });
          }
          if (originalTimeout.current === timeout) {
            window.clearTimeout(timeout);
            originalTimeout.current = null;
          }
          setOriginalSource(source);
          setOriginalState("loaded");
        })
        .catch(() => {
          if (
            generation.current !== requestGeneration ||
            originalAttempt.current !== requestAttempt
          )
            return;
          const cached = originalCacheRef.current.get(target.id);
          if (
            attemptedSource !== null &&
            cached?.version === previewAssetVersion(target) &&
            cached.source === attemptedSource
          ) {
            originalCacheRef.current.delete(target.id);
            originalCacheBytesRef.current -= cached.estimatedBytes;
          }
          if (originalTimeout.current === timeout) {
            window.clearTimeout(timeout);
            originalTimeout.current = null;
          }
          setOriginalState("error");
        });
    },
    [loadOriginalForAsset],
  );

  useLayoutEffect(() => {
    const requestGeneration = ++generation.current;
    // The preview source is an async resource; clear it when the asset identity changes.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setThumbnailSource(null);
    setScreenSource(null);
    setOriginalSource(null);
    setLoadState(assetId !== null ? "loading" : "loaded");
    setOriginalState("idle");
    setNaturalSize({ width: assetWidth, height: assetHeight });
    const stageRect = stageRef.current?.getBoundingClientRect() ?? null;
    const measuredFitScale = calculateFitScale(stageRect, {
      width: assetWidth,
      height: assetHeight,
    });
    setStageSize(
      stageRect ? { width: stageRect.width, height: stageRect.height } : { width: 0, height: 0 },
    );
    if (measuredFitScale !== null) setFitScale(measuredFitScale);
    setZoom("fit");
    setOffset({ x: 0, y: 0 });
    setDragging(false);
    removeQueuedOriginalsExcept(
      active && assetId !== null ? `${assetId}:${assetVersionKey}` : null,
    );

    if (assetId === null) return undefined;

    const requestAsset = assetRef.current;
    if (!requestAsset) return undefined;

    void requestThumbnail(requestAsset.id, 0)
      .then((thumbnail) => {
        if (generation.current !== requestGeneration) return;
        setThumbnailSource(thumbnail);
        // A cached thumbnail is already a valid visible preview.  The larger
        // preview continues loading in the background without covering it
        // with a loading state.
        setLoadState("loaded");
      })
      .catch(() => undefined);

    const timeout = window.setTimeout(() => {
      if (generation.current !== requestGeneration) return;
      setLoadState((current) => (current === "loaded" ? current : "error"));
    }, PREVIEW_TIMEOUT_MS);
    void (async () => {
      try {
        const screen = await fetchPreview(assetId, "screen");
        if (generation.current !== requestGeneration) return;
        setScreenSource(screen);
        setLoadState("loaded");
      } catch {
        if (generation.current !== requestGeneration) return;
        setLoadState("error");
      } finally {
        window.clearTimeout(timeout);
      }
    })();
    return () => {
      window.clearTimeout(timeout);
      generation.current += 1;
    };
  }, [
    active,
    assetHeight,
    assetId,
    assetVersionKey,
    assetWidth,
    loadOriginalForAsset,
    removeQueuedOriginalsExcept,
  ]);

  useEffect(() => {
    const target = assetRef.current;
    if (!active || !target) return undefined;
    requestOriginalForAsset(target);
    return () => {
      originalAttempt.current += 1;
      if (originalTimeout.current !== null) {
        window.clearTimeout(originalTimeout.current);
        originalTimeout.current = null;
      }
    };
  }, [active, assetHeight, assetId, assetVersionKey, assetWidth, requestOriginalForAsset]);

  useEffect(() => {
    const targets = active ? prefetchAssets.slice(1, 3) : prefetchAssets.slice(0, 1);
    if (targets.length === 0) return undefined;
    const timer = window.setTimeout(() => {
      targets.forEach((target) => {
        void requestThumbnail(target.id, 0).catch(() => undefined);
      });
    }, PREVIEW_PREFETCH_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [active, assetId, prefetchAssets]);

  useEffect(() => {
    if (!active) return undefined;
    const targets = prefetchAssets
      .slice(1, 3)
      .filter(
        (target) =>
          Number.isFinite(target.fileSize) && target.fileSize <= MAX_ORIGINAL_PREFETCH_FILE_BYTES,
      );
    if (targets.length === 0) return undefined;
    const timer = window.setTimeout(() => {
      targets.forEach((target) => {
        void loadOriginalForAsset(target, "prefetch").catch(() => undefined);
      });
    }, PREVIEW_PREFETCH_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [active, assetId, assetVersionKey, loadOriginalForAsset, prefetchAssets]);

  useEffect(() => {
    if (!active) return undefined;
    const stage = stageRef.current;
    if (!stage) return undefined;
    const naturalWidth = naturalSize.width;
    const naturalHeight = naturalSize.height;
    const updateFit = () => {
      const rect = stage.getBoundingClientRect();
      const nextFitScale = calculateFitScale(rect, {
        width: naturalWidth,
        height: naturalHeight,
      });
      if (nextFitScale === null) return;
      setStageSize({ width: rect.width, height: rect.height });
      setFitScale(nextFitScale);
      if (zoom === "fit") setOffset({ x: 0, y: 0 });
    };
    updateFit();
    window.addEventListener("resize", updateFit);
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(updateFit);
    observer?.observe(stage);
    return () => {
      window.removeEventListener("resize", updateFit);
      observer?.disconnect();
    };
  }, [active, naturalSize.height, naturalSize.width, zoom]);

  function currentScale() {
    return zoom === "fit" ? fitScale : zoom;
  }

  function constrainPan(nextOffset: { x: number; y: number }, scale = currentScale()) {
    const rect = stageRef.current?.getBoundingClientRect();
    if (!rect) return nextOffset;
    const maxX = Math.max(0, (naturalSize.width * scale - rect.width) / 2);
    const maxY = Math.max(0, (naturalSize.height * scale - rect.height) / 2);
    return {
      x: Math.max(-maxX, Math.min(maxX, nextOffset.x)),
      y: Math.max(-maxY, Math.min(maxY, nextOffset.y)),
    };
  }

  function loadOriginalIfNeeded() {
    if (!asset || originalSource || originalState === "loading" || originalState === "loaded")
      return;
    requestOriginalForAsset(asset);
  }

  function retryScreenPreview() {
    if (!asset) return;
    const requestGeneration = generation.current;
    setLoadState("loading");
    void fetchPreview(asset.id, "screen")
      .then((source) => {
        if (generation.current !== requestGeneration) return;
        setScreenSource(source);
        setLoadState("loaded");
      })
      .catch(() => {
        if (generation.current === requestGeneration) setLoadState("error");
      });
  }

  function onScreenError() {
    setScreenSource(null);
    setLoadState("error");
  }

  function onOriginalError(failedAssetId: number, failedVersion: string, failedSource: string) {
    const currentAsset = assetRef.current;
    if (
      currentAsset?.id !== failedAssetId ||
      previewAssetVersion(currentAsset) !== failedVersion ||
      originalSourceRef.current !== failedSource
    )
      return;
    if (asset) {
      const cached = originalCacheRef.current.get(asset.id);
      if (cached?.version === previewAssetVersion(asset)) {
        originalCacheRef.current.delete(asset.id);
        originalCacheBytesRef.current -= cached.estimatedBytes;
      }
    }
    originalSourceRef.current = null;
    originalAttempt.current += 1;
    if (originalTimeout.current !== null) {
      window.clearTimeout(originalTimeout.current);
      originalTimeout.current = null;
    }
    setOriginalSource(null);
    setOriginalState("error");
  }

  function retryOriginalPreview() {
    if (!asset) return;
    requestOriginalForAsset(asset);
  }

  function zoomAround(next: number | "fit", anchor = { x: 0, y: 0 }) {
    if (next === "fit") {
      setZoom("fit");
      setOffset({ x: 0, y: 0 });
      updateFitMeasurement();
      return;
    }
    const previousScale = currentScale();
    const ratio = next / Math.max(previousScale, 0.0001);
    const nextOffset = {
      x: anchor.x - (anchor.x - offset.x) * ratio,
      y: anchor.y - (anchor.y - offset.y) * ratio,
    };
    setZoom(next);
    setOffset(next < fitScale ? { x: 0, y: 0 } : constrainPan(nextOffset, next));
    if (next >= 1) loadOriginalIfNeeded();
  }

  function onWheel(event: React.WheelEvent<HTMLDivElement>) {
    if (
      event.target instanceof Element &&
      event.target.closest("button, input, select, textarea, a")
    )
      return;
    event.preventDefault();
    const oldScale = currentScale();
    const deltaY =
      event.deltaMode === 1
        ? event.deltaY * 16
        : event.deltaMode === 2
          ? event.deltaY * Math.max(event.currentTarget.clientHeight, 1)
          : event.deltaY;
    const nextScale = smoothZoomLevel(oldScale, deltaY);
    zoomAround(nextScale);
  }

  function onPointerDown(event: React.PointerEvent<HTMLDivElement>) {
    if (
      event.target instanceof Element &&
      event.target.closest("button, input, select, textarea, a")
    )
      return;
    if (currentScale() <= fitScale) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture?.(event.pointerId);
    setDragging(true);
    setDragStart({ x: event.clientX - offset.x, y: event.clientY - offset.y });
  }

  function onPointerMove(event: React.PointerEvent<HTMLDivElement>) {
    if (dragging)
      setOffset(constrainPan({ x: event.clientX - dragStart.x, y: event.clientY - dragStart.y }));
  }

  function onPointerUp(event: React.PointerEvent<HTMLDivElement>) {
    if (event.currentTarget.hasPointerCapture?.(event.pointerId))
      event.currentTarget.releasePointerCapture?.(event.pointerId);
    setDragging(false);
  }

  function onDoubleClick(event: React.MouseEvent<HTMLDivElement>) {
    if (zoom === "fit") {
      const rect = event.currentTarget.getBoundingClientRect();
      zoomAround(1, {
        x: event.clientX - rect.left - rect.width / 2,
        y: event.clientY - rect.top - rect.height / 2,
      });
    } else {
      zoomAround("fit");
    }
  }

  function updateFitMeasurement(size = naturalSize) {
    const rect = stageRef.current?.getBoundingClientRect();
    const nextFitScale = calculateFitScale(rect ?? null, size);
    if (nextFitScale === null) return;
    setStageSize({ width: rect!.width, height: rect!.height });
    setFitScale(nextFitScale);
    if (zoom === "fit") setOffset({ x: 0, y: 0 });
  }

  function onImageLoad(size: { width: number; height: number }) {
    // Asset dimensions are already normalized for EXIF orientation during
    // import.  Replacing them with HTMLImageElement.naturalWidth/Height
    // after the original arrives can swap the axes for rotated JPEGs and
    // briefly animate the preview to the wrong fit scale.
    if (assetWidth > 1 && assetHeight > 1) return;
    if (!Number.isFinite(size.width) || !Number.isFinite(size.height)) return;
    const nextSize = {
      width: Math.max(1, size.width),
      height: Math.max(1, size.height),
    };
    setNaturalSize(nextSize);
    updateFitMeasurement(nextSize);
  }

  function centerNavigatorAt(point: { x: number; y: number }) {
    const scale = currentScale();
    setOffset(
      constrainPan(
        {
          x: (0.5 - point.x) * naturalSize.width * scale,
          y: (0.5 - point.y) * naturalSize.height * scale,
        },
        scale,
      ),
    );
  }

  const displayScale = currentScale();
  const displaySource = originalSource ?? screenSource ?? thumbnailSource;
  const zoomLabel = zoom === "fit" ? formatZoomPercent(fitScale) : formatZoomPercent(zoom);
  const navigatorFrame = useMemo(() => {
    const scale = Math.max(displayScale, 0.0001);
    const imageWidth = Math.max(naturalSize.width, 1) * scale;
    const imageHeight = Math.max(naturalSize.height, 1) * scale;
    const viewportWidth = stageSize.width || imageWidth;
    const viewportHeight = stageSize.height || imageHeight;
    const width = Math.min(1, viewportWidth / imageWidth);
    const height = Math.min(1, viewportHeight / imageHeight);
    const centerX = 0.5 - offset.x / imageWidth;
    const centerY = 0.5 - offset.y / imageHeight;
    return {
      left: Math.max(0, Math.min(1 - width, centerX - width / 2)),
      top: Math.max(0, Math.min(1 - height, centerY - height / 2)),
      width,
      height,
    };
  }, [displayScale, naturalSize.height, naturalSize.width, offset.x, offset.y, stageSize]);

  const navigator = asset
    ? {
        source: screenSource,
        naturalSize,
        frame: navigatorFrame,
        zoomLabel,
        onCenterAt: centerNavigatorAt,
      }
    : null;

  return {
    asset,
    assetVersionKey,
    stageRef,
    thumbnailSource,
    screenSource,
    originalSource,
    displaySource,
    loadState,
    originalState,
    naturalSize,
    fitScale,
    displayScale,
    zoom,
    offset,
    dragging,
    zoomLabel,
    navigatorFrame,
    navigator,
    onImageLoad,
    onWheel,
    onPointerDown,
    onPointerMove,
    onPointerUp,
    onPointerCancel: () => setDragging(false),
    onDoubleClick,
    retryScreenPreview,
    onScreenError,
    onOriginalError,
    retryOriginalPreview,
  };
}
