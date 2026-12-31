import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

import { fetchCaptureMetadataOptions } from "../api";
import {
  CAPTURE_METADATA_FIELDS,
  emptyCaptureMetadataFilter,
  normalizeCaptureMetadataFilter,
  type AssetFilter,
  type AssetQueryV1,
  type CaptureMetadataField,
  type CaptureMetadataOption,
} from "../types";
import { CAPTURE_METADATA_FIELD_LABELS, captureMetadataValueLabel } from "../captureMetadata";

import "./captureMetadataDrawer.css";

interface CaptureMetadataFilterProps {
  query: AssetQueryV1;
  filter: AssetFilter;
  refreshKey: number;
  onFilterChange: (filter: AssetFilter) => void;
}

type FieldRequestState = {
  key: string;
  status: "loading" | "ready" | "error";
  options: CaptureMetadataOption[];
};

type DrawerPosition = {
  left: number;
  top: number;
  width: number;
  placement: "right" | "left" | "overlay";
};

const DRAWER_WIDTH = 288;
const DRAWER_VIEWPORT_MARGIN = 12;
const DRAWER_TRIGGER_GAP = 8;

export function CaptureMetadataFilter({
  query,
  filter,
  refreshKey,
  onFilterChange,
}: CaptureMetadataFilterProps) {
  const [openField, setOpenField] = useState<CaptureMetadataField | null>(null);
  const [portalRoot, setPortalRoot] = useState<HTMLElement | null>(null);
  const [drawerPosition, setDrawerPosition] = useState<DrawerPosition | null>(null);
  const [search, setSearch] = useState("");
  const [retryToken, setRetryToken] = useState(0);
  const [requestState, setRequestState] = useState<FieldRequestState | null>(null);
  const filterRootRef = useRef<HTMLDivElement | null>(null);
  const drawerRef = useRef<HTMLDivElement | null>(null);
  const triggerRefs = useRef(new Map<CaptureMetadataField, HTMLButtonElement>());
  const focusDrawerOnOpen = useRef(false);
  const optionsPanelId = useId();
  const captureMetadata = normalizeCaptureMetadataFilter(filter.captureMetadata);
  const facetQueryKey = openField ? createFacetQueryKey(query, openField) : null;
  const requestKey =
    openField && facetQueryKey ? `${openField}:${refreshKey}:${retryToken}:${facetQueryKey}` : null;
  const selectedCount = CAPTURE_METADATA_FIELDS.reduce(
    (count, field) => count + captureMetadata[field].length,
    0,
  );
  const activeRequest = requestState?.key === requestKey ? requestState : null;
  const options = activeRequest?.options ?? [];
  const isLoading =
    openField !== null && activeRequest?.status !== "ready" && activeRequest?.status !== "error";

  useLayoutEffect(() => {
    const root = filterRootRef.current?.closest<HTMLElement>(".photo-app") ?? document.body;
    setPortalRoot(root);
  }, []);

  useEffect(() => {
    if (!openField || !facetQueryKey || !requestKey) return undefined;
    let current = true;
    void fetchCaptureMetadataOptions(JSON.parse(facetQueryKey) as AssetQueryV1, openField)
      .then((result) => {
        if (current) setRequestState({ key: requestKey, status: "ready", options: result });
      })
      .catch(() => {
        if (!current) return;
        setRequestState({ key: requestKey, status: "error", options: [] });
      });
    return () => {
      current = false;
    };
  }, [facetQueryKey, openField, requestKey]);

  const updateDrawerPosition = useCallback(() => {
    if (!openField) return;
    const anchor = triggerRefs.current.get(openField);
    if (!anchor) return;

    const anchorRect = anchor.getBoundingClientRect();
    const sidebarModule = anchor.closest<HTMLElement>(".sidebar-filter-module");
    const sidebarModuleRect = sidebarModule?.getBoundingClientRect();
    const scrollAreaRect = anchor
      .closest<HTMLElement>(".sidebar-filter-area")
      ?.getBoundingClientRect();
    const verticalClipRect =
      scrollAreaRect && scrollAreaRect.height > 0
        ? scrollAreaRect
        : sidebarModuleRect && sidebarModuleRect.height > 0
          ? sidebarModuleRect
          : null;
    if (
      anchorRect.height > 0 &&
      ((verticalClipRect &&
        (anchorRect.bottom <= verticalClipRect.top || anchorRect.top >= verticalClipRect.bottom)) ||
        anchorRect.bottom <= 0 ||
        anchorRect.top >= window.innerHeight)
    ) {
      setOpenField(null);
      setDrawerPosition(null);
      return;
    }
    const horizontalAnchorRect =
      sidebarModuleRect && sidebarModuleRect.width > 0 ? sidebarModuleRect : anchorRect;
    const viewportWidth = window.innerWidth;
    const viewportHeight = window.innerHeight;
    const maxWidth = Math.max(0, viewportWidth - DRAWER_VIEWPORT_MARGIN * 2);
    const width = Math.min(DRAWER_WIDTH, maxWidth);
    const rightPosition = horizontalAnchorRect.right + DRAWER_TRIGGER_GAP;
    const leftPosition = horizontalAnchorRect.left - DRAWER_TRIGGER_GAP - width;
    const maximumLeft = Math.max(
      DRAWER_VIEWPORT_MARGIN,
      viewportWidth - width - DRAWER_VIEWPORT_MARGIN,
    );

    let left: number;
    let placement: DrawerPosition["placement"];
    if (rightPosition + width <= viewportWidth - DRAWER_VIEWPORT_MARGIN) {
      left = rightPosition;
      placement = "right";
    } else if (leftPosition >= DRAWER_VIEWPORT_MARGIN) {
      left = leftPosition;
      placement = "left";
    } else {
      left = clamp(horizontalAnchorRect.left, DRAWER_VIEWPORT_MARGIN, maximumLeft);
      placement = "overlay";
    }

    const drawerHeight = drawerRef.current?.getBoundingClientRect().height;
    const availableHeight = Math.max(0, viewportHeight - DRAWER_VIEWPORT_MARGIN * 2);
    const measuredHeight =
      drawerHeight && drawerHeight > 0 ? drawerHeight : Math.min(420, availableHeight);
    const maximumTop = Math.max(
      DRAWER_VIEWPORT_MARGIN,
      viewportHeight - DRAWER_VIEWPORT_MARGIN - measuredHeight,
    );
    const alignedTop = verticalClipRect
      ? Math.max(anchorRect.top, verticalClipRect.top)
      : anchorRect.top;
    const top = clamp(alignedTop, DRAWER_VIEWPORT_MARGIN, maximumTop);
    const nextPosition = { left, top, width, placement };

    setDrawerPosition((current) =>
      current &&
      current.left === nextPosition.left &&
      current.top === nextPosition.top &&
      current.width === nextPosition.width &&
      current.placement === nextPosition.placement
        ? current
        : nextPosition,
    );
  }, [openField]);

  useEffect(() => {
    if (!openField) return undefined;
    const isInsideBlockingDialog = (target: EventTarget | null) =>
      target instanceof Element && Boolean(target.closest('[role="dialog"][aria-modal="true"]'));
    const handlePointerDown = (event: PointerEvent) => {
      const target = event.target;
      if (isInsideBlockingDialog(target)) return;
      if (
        target instanceof Node &&
        (filterRootRef.current?.contains(target) || drawerRef.current?.contains(target))
      ) {
        return;
      }
      setOpenField(null);
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || event.isComposing) return;
      if (isInsideBlockingDialog(event.target)) return;
      event.preventDefault();
      event.stopPropagation();
      triggerRefs.current.get(openField)?.focus();
      setOpenField(null);
    };

    document.addEventListener("pointerdown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("pointerdown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [openField]);

  const selectedValues = openField ? captureMetadata[openField] : [];
  const optionValues = new Set(options.map((option) => option.value));
  const visibleOptions = [
    ...options,
    ...selectedValues
      .filter((value) => !optionValues.has(value))
      .map((value) => ({
        value,
        label: openField ? captureMetadataValueLabel(openField, value) : value,
        assetCount: 0,
      })),
  ];
  const trimmedSearch = search.trim().toLocaleLowerCase();
  const filteredOptions = trimmedSearch
    ? visibleOptions.filter((option) => option.label.toLocaleLowerCase().includes(trimmedSearch))
    : visibleOptions;
  const isSearchVisible = visibleOptions.length > 12;

  useLayoutEffect(() => {
    if (!openField || !portalRoot) return undefined;
    updateDrawerPosition();
    const reposition = () => updateDrawerPosition();
    window.addEventListener("resize", reposition);
    document.addEventListener("scroll", reposition, true);
    return () => {
      window.removeEventListener("resize", reposition);
      document.removeEventListener("scroll", reposition, true);
    };
  }, [
    activeRequest?.status,
    filteredOptions.length,
    openField,
    portalRoot,
    search,
    selectedValues.length,
    updateDrawerPosition,
  ]);

  useLayoutEffect(() => {
    if (!openField || !drawerPosition || !focusDrawerOnOpen.current) return;
    drawerRef.current?.focus({ preventScroll: true });
    focusDrawerOnOpen.current = false;
  }, [drawerPosition, openField]);

  const setSelectedValues = (field: CaptureMetadataField, values: string[]) => {
    onFilterChange({
      ...filter,
      captureMetadata: { ...emptyCaptureMetadataFilter(), ...captureMetadata, [field]: values },
    });
  };
  const toggleValue = (field: CaptureMetadataField, value: string) => {
    const selected = captureMetadata[field];
    setSelectedValues(
      field,
      selected.includes(value) ? selected.filter((item) => item !== value) : [...selected, value],
    );
  };

  return (
    <div className="capture-metadata-filter" ref={filterRootRef}>
      <div className="capture-metadata-field-grid" role="group" aria-label="按拍摄参数筛选">
        {CAPTURE_METADATA_FIELDS.map((field) => {
          const selected = captureMetadata[field];
          const expanded = field === openField;
          return (
            <button
              className={
                expanded
                  ? "capture-metadata-field-toggle is-open"
                  : selected.length > 0
                    ? "capture-metadata-field-toggle is-active"
                    : "capture-metadata-field-toggle"
              }
              type="button"
              key={field}
              ref={(button) => {
                if (button) triggerRefs.current.set(field, button);
                else triggerRefs.current.delete(field);
              }}
              aria-expanded={expanded}
              aria-controls={expanded ? optionsPanelId : undefined}
              onClick={(event) => {
                setSearch("");
                setDrawerPosition(null);
                focusDrawerOnOpen.current = !expanded && event.detail === 0;
                setOpenField(expanded ? null : field);
              }}
            >
              <span>{CAPTURE_METADATA_FIELD_LABELS[field]}</span>
              {selected.length > 0 ? <small>{selected.length}</small> : null}
            </button>
          );
        })}
      </div>
      {selectedCount > 0 ? (
        <button
          className="capture-metadata-clear-all"
          type="button"
          aria-label="清除全部拍摄参数筛选"
          onClick={() =>
            onFilterChange({ ...filter, captureMetadata: emptyCaptureMetadataFilter() })
          }
        >
          清除拍摄参数
        </button>
      ) : null}

      {openField && portalRoot
        ? createPortal(
            <div
              key={openField}
              id={optionsPanelId}
              ref={drawerRef}
              className="capture-metadata-options-panel capture-metadata-drawer"
              data-placement={drawerPosition?.placement ?? "right"}
              tabIndex={-1}
              style={
                drawerPosition
                  ? {
                      left: `${drawerPosition.left}px`,
                      top: `${drawerPosition.top}px`,
                      width: `${drawerPosition.width}px`,
                    }
                  : undefined
              }
              role="region"
              aria-label={`${CAPTURE_METADATA_FIELD_LABELS[openField]}选项`}
            >
              <div className="capture-metadata-options-heading">
                <strong>{CAPTURE_METADATA_FIELD_LABELS[openField]}</strong>
                <div className="capture-metadata-drawer-actions">
                  {selectedValues.length > 0 ? (
                    <button
                      className="capture-metadata-action"
                      type="button"
                      aria-label={`清除${CAPTURE_METADATA_FIELD_LABELS[openField]}筛选`}
                      onClick={() => setSelectedValues(openField, [])}
                    >
                      清除
                    </button>
                  ) : null}
                  <button
                    className="capture-metadata-action"
                    type="button"
                    aria-label="关闭拍摄参数选项"
                    onClick={() => {
                      triggerRefs.current.get(openField)?.focus();
                      setOpenField(null);
                    }}
                  >
                    关闭
                  </button>
                </div>
              </div>

              {selectedValues.length > 0 &&
              (isLoading || activeRequest?.status === "error" || trimmedSearch.length > 0) ? (
                <div
                  className="capture-metadata-selected"
                  aria-label={`已选${CAPTURE_METADATA_FIELD_LABELS[openField]}`}
                >
                  {selectedValues.map((value) => {
                    const label = findOptionLabel(options, openField, value);
                    return (
                      <span className="capture-metadata-selected-chip" key={value}>
                        <span>{label}</span>
                        <button
                          type="button"
                          aria-label={`移除${CAPTURE_METADATA_FIELD_LABELS[openField]}筛选：${label}`}
                          onClick={() =>
                            setSelectedValues(
                              openField,
                              selectedValues.filter((item) => item !== value),
                            )
                          }
                        >
                          ×
                        </button>
                      </span>
                    );
                  })}
                </div>
              ) : null}

              {isSearchVisible ? (
                <input
                  className="capture-metadata-search"
                  type="search"
                  aria-label={`搜索${CAPTURE_METADATA_FIELD_LABELS[openField]}选项`}
                  placeholder={`搜索${CAPTURE_METADATA_FIELD_LABELS[openField]}`}
                  value={search}
                  onChange={(event) => setSearch(event.target.value)}
                />
              ) : null}

              {isLoading ? (
                <p className="capture-metadata-state" role="status">
                  正在加载选项…
                </p>
              ) : activeRequest?.status === "error" ? (
                <div className="capture-metadata-error" role="alert">
                  <span>选项加载失败</span>
                  <button
                    className="capture-metadata-action"
                    type="button"
                    onClick={() => setRetryToken((current) => current + 1)}
                  >
                    重试
                  </button>
                </div>
              ) : filteredOptions.length > 0 ? (
                <div
                  className="capture-metadata-options"
                  data-field={openField}
                  role="group"
                  aria-label={`${CAPTURE_METADATA_FIELD_LABELS[openField]}值`}
                >
                  {filteredOptions.map((option) => {
                    const selected = selectedValues.includes(option.value);
                    return (
                      <button
                        className={
                          selected
                            ? "capture-metadata-option is-selected"
                            : "capture-metadata-option"
                        }
                        type="button"
                        key={option.value}
                        aria-pressed={selected}
                        title={option.label}
                        onClick={() => toggleValue(openField, option.value)}
                      >
                        <span>{option.label}</span>
                        <small>{option.assetCount}</small>
                      </button>
                    );
                  })}
                </div>
              ) : activeRequest?.status === "ready" ? (
                <p className="capture-metadata-state" role="status">
                  {visibleOptions.length === 0 ? "当前条件下没有拍摄参数" : "没有匹配的拍摄参数"}
                </p>
              ) : null}
            </div>,
            portalRoot,
          )
        : null}
    </div>
  );
}

function clamp(value: number, minimum: number, maximum: number): number {
  return Math.min(Math.max(value, minimum), maximum);
}

function findOptionLabel(
  options: CaptureMetadataOption[],
  field: CaptureMetadataField,
  value: string,
): string {
  return (
    options.find((option) => option.value === value)?.label ??
    captureMetadataValueLabel(field, value)
  );
}

function createFacetQueryKey(query: AssetQueryV1, field: CaptureMetadataField): string {
  const captureMetadata = {
    ...emptyCaptureMetadataFilter(),
    ...query.filter.captureMetadata,
    [field]: [],
  };
  return JSON.stringify({
    ...query,
    filter: { ...query.filter, captureMetadata },
    sort: "capture_time",
    direction: "desc",
    page: 1,
    pageSize: 120,
  });
}
