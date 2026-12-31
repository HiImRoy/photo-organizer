import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
} from "react";
import { createPortal } from "react-dom";

import {
  CAPTURE_METADATA_FIELDS,
  type AssetFilter,
  type AssetQueryV1,
  type BrowseNode,
  type CollectionSummary,
  type LibrarySummary,
  type SemanticGroupSummary,
  type SemanticLabelDescriptor,
} from "../types";
import { DEFAULT_COLOR_HUE_STRICTNESS } from "../colorFilter";
import { fetchSubjectCounts } from "../api";
import { canonicalSubjectFilterValue, subjectFilterOptions } from "../classificationLabels";
import { ColorRangeFilter } from "./ColorRangeFilter";
import { CaptureMetadataFilter } from "./CaptureMetadataFilter";
import { AdvancedPhotoFilters } from "./AdvancedPhotoFilters";
import { BooksIcon, ChevronIcon, FolderIcon, HeartFolderIcon, LibraryIcon } from "./Icons";
import { RangePair } from "./RangePair";
import "./sidebarDensity.css";
import "./compactPhotoControls.css";

interface SidebarProps {
  libraries: LibrarySummary[];
  browseNodes: BrowseNode[];
  selectedLibraryId: number | null;
  groups: SemanticGroupSummary[];
  catalog: SemanticLabelDescriptor[];
  filter: AssetFilter;
  query: AssetQueryV1;
  refreshKey: number;
  collections: CollectionSummary[];
  allSourceActive: boolean;
  favoriteSourceActive: boolean;
  activeCollectionId: number | null;
  browseRootActive: boolean;
  libraryPanelRatio: number | null;
  onLibraryPanelRatioChange: (ratio: number) => void;
  onImportLibrary: () => void;
  onCreateCollection: (name: string, parentCollectionId: number | null) => void;
  onSelectLibrary: (id: number) => void;
  onRescanLibrary: (library: LibrarySummary) => void;
  onRelinkLibrary: (library: LibrarySummary) => void;
  isRelinkDisabled: boolean;
  onReanalyzeLibrary: (library: LibrarySummary) => void;
  isReanalysisDisabled: (library: LibrarySummary) => boolean;
  onOpenLibrary: (library: LibrarySummary) => void;
  onShowLibraryInfo: (library: LibrarySummary) => void;
  onRemoveLibrary: (library: LibrarySummary) => void;
  onChangeLibraryParent: (library: LibrarySummary, parentLibraryId: number | null) => void;
  assetDropTargetLibraryId: number | null;
  onFilterChange: (filter: AssetFilter) => void;
  onSelectAll: () => void;
  onSelectFavorites: () => void;
  onSelectCollection: (collectionId: number) => void;
  onRenameCollection: (collection: CollectionSummary) => void;
  onMoveCollection: (collection: CollectionSummary) => void;
  onDeleteCollection: (collection: CollectionSummary, hasChildren: boolean) => void;
}

interface LibraryMenuPosition {
  left: number;
  top: number;
}

export function resetToneColorFilters(filter: AssetFilter): AssetFilter {
  return {
    ...filter,
    toneLabels: [],
    colorCategories: [],
    saturationLevels: [],
    colorHueCenter: null,
    colorHueWidth: null,
    colorHueStrictness: DEFAULT_COLOR_HUE_STRICTNESS,
    brightnessMin: null,
    brightnessMax: null,
    saturationMin: null,
    saturationMax: null,
  };
}

function hasToneColorFilters(filter: AssetFilter) {
  return (
    filter.toneLabels.length > 0 ||
    filter.colorCategories.length > 0 ||
    filter.saturationLevels.length > 0 ||
    filter.colorHueCenter !== null ||
    filter.colorHueWidth !== null ||
    filter.colorHueStrictness !== DEFAULT_COLOR_HUE_STRICTNESS ||
    filter.brightnessMin !== null ||
    filter.brightnessMax !== null ||
    filter.saturationMin !== null ||
    filter.saturationMax !== null
  );
}

const LIBRARY_MENU_VIEWPORT_MARGIN = 8;
const LIBRARY_MENU_ANCHOR_GAP = 4;

function clampPosition(value: number, min: number, max: number) {
  return Math.max(min, Math.min(max, value));
}

export function Sidebar(props: SidebarProps) {
  const {
    libraries,
    browseNodes,
    selectedLibraryId,
    catalog,
    filter,
    query,
    refreshKey,
    collections,
    allSourceActive,
    favoriteSourceActive,
    activeCollectionId,
    browseRootActive,
    libraryPanelRatio,
    onLibraryPanelRatioChange,
    onImportLibrary,
    onCreateCollection,
    onSelectLibrary,
    onRescanLibrary,
    onRelinkLibrary,
    isRelinkDisabled,
    onReanalyzeLibrary,
    isReanalysisDisabled,
    onOpenLibrary,
    onShowLibraryInfo,
    onRemoveLibrary,
    onChangeLibraryParent,
    assetDropTargetLibraryId,
    onFilterChange,
    onSelectAll,
    onSelectFavorites,
    onSelectCollection,
    onRenameCollection,
    onMoveCollection,
    onDeleteCollection,
  } = props;
  const [collapsedLibraryIds, setCollapsedLibraryIds] = useState<Set<number>>(new Set());
  const [collapsedCollectionIds, setCollapsedCollectionIds] = useState<Set<number>>(new Set());
  const [openLibraryMenuId, setOpenLibraryMenuId] = useState<number | null>(null);
  const [openCollectionMenuId, setOpenCollectionMenuId] = useState<number | null>(null);
  const libraryMenuPortalRoot = document.querySelector<HTMLElement>(".photo-app");
  const [addMenuOpen, setAddMenuOpen] = useState(false);
  const [createCollectionOpen, setCreateCollectionOpen] = useState(false);
  const [newCollectionName, setNewCollectionName] = useState("");
  const [newCollectionParentId, setNewCollectionParentId] = useState<number | null>(null);
  const [draggingLibraryId, setDraggingLibraryId] = useState<number | null>(null);
  const [dropTargetId, setDropTargetId] = useState<number | "root" | null>(null);
  // Subject options describe the current scope with the subject filter removed.
  // Keep the result keyed to prevent old requests from displaying stale counts.
  const subjectQueryKey = JSON.stringify({
    ...query,
    page: 1,
    pageSize: 120,
    sort: "file_name",
    sortColor: undefined,
    direction: "asc",
    filter: { ...query.filter, auxiliaryTags: [], excludedAuxiliaryTags: [], semanticMatch: "any" },
  });
  const subjectRequestKey = `${refreshKey}:${subjectQueryKey}`;
  const [subjectCounts, setSubjectCounts] = useState<{
    key: string;
    groups: SemanticGroupSummary[];
  } | null>(null);
  useEffect(() => {
    let current = true;
    const timer = window.setTimeout(() => {
      void fetchSubjectCounts(JSON.parse(subjectQueryKey) as AssetQueryV1)
        .then((result) => {
          if (current) setSubjectCounts({ key: subjectRequestKey, groups: result });
        })
        .catch(() => {
          if (current) setSubjectCounts({ key: subjectRequestKey, groups: [] });
        });
    }, 120);
    return () => {
      current = false;
      window.clearTimeout(timer);
    };
  }, [subjectQueryKey, subjectRequestKey]);
  const currentSubjectCounts = subjectCounts?.key === subjectRequestKey ? subjectCounts.groups : [];
  const pointerDragRef = useRef<PointerDragState | null>(null);
  const suppressLibraryClickRef = useRef(false);
  const librariesRef = useRef(libraries);
  const onChangeLibraryParentRef = useRef(onChangeLibraryParent);
  const libraryTree = buildLibraryTree(libraries);
  const sourceNodes = browseNodes.some((node) => node.kind === "source")
    ? browseNodes
        .filter((node): node is Extract<BrowseNode, { kind: "source" }> => node.kind === "source")
        .map(browseSourceNodeToLibraryTreeNode)
    : libraryTree;
  const browseCollectionNodes = browseNodes.filter(
    (node): node is Extract<BrowseNode, { kind: "collection" }> => node.kind === "collection",
  );
  // `browseNodes` is normally the only source for the library tree. Falling back
  // to the collection list keeps user-created libraries visible when that
  // request fails or is still pending, instead of silently rendering an empty
  // sidebar (source nodes already have the same kind of fallback).
  const collectionNodes =
    browseCollectionNodes.length > 0 || collections.length === 0
      ? browseCollectionNodes
      : buildCollectionNodesFromSummaries(collections);
  const manualCollections = collections.filter(
    (collection) => collection.collectionKind === "manual",
  );
  const effectiveLibraryPanelRatio = libraryPanelRatio ?? 1 / 3;
  const sidebarStyle = {
    "--sidebar-library-track": `${effectiveLibraryPanelRatio}fr`,
    "--sidebar-filter-track": `${1 - effectiveLibraryPanelRatio}fr`,
  } as CSSProperties;
  const captureMetadataSelectionCount = CAPTURE_METADATA_FIELDS.reduce(
    (count, field) => count + (filter.captureMetadata?.[field].length ?? 0),
    0,
  );

  useEffect(() => {
    librariesRef.current = libraries;
    onChangeLibraryParentRef.current = onChangeLibraryParent;
  }, [libraries, onChangeLibraryParent]);

  useEffect(() => {
    const findDropTarget = (event: PointerEvent): number | "root" | null => {
      const directElement = event.target instanceof Element ? event.target : null;
      const directRow = directElement?.closest<HTMLElement>("[data-library-drop-id]");
      if (directRow) {
        const libraryId = Number(directRow.dataset.libraryDropId);
        return Number.isInteger(libraryId) ? libraryId : null;
      }
      if (directElement?.closest("[data-library-root-drop]")) return "root";

      const pointElement =
        typeof document.elementFromPoint === "function"
          ? document.elementFromPoint(event.clientX, event.clientY)
          : null;
      const element = pointElement ?? directElement;
      if (!(element instanceof Element)) return null;
      const row = element.closest<HTMLElement>("[data-library-drop-id]");
      if (row) {
        const libraryId = Number(row.dataset.libraryDropId);
        return Number.isInteger(libraryId) ? libraryId : null;
      }
      return element.closest("[data-library-root-drop]") ? "root" : null;
    };

    const isValidDropTarget = (sourceId: number, target: number | "root" | null) => {
      if (target === "root") {
        return librariesRef.current.some(
          (library) => library.id === sourceId && library.parentLibraryId !== null,
        );
      }
      return target !== null && canDropLibrary(sourceId, target, librariesRef.current);
    };

    const handlePointerMove = (event: PointerEvent) => {
      const drag = pointerDragRef.current;
      const pointerId = event.pointerId || 1;
      if (!drag || drag.pointerId !== pointerId) return;

      const distance = Math.hypot(event.clientX - drag.startX, event.clientY - drag.startY);
      if (!drag.active && distance < 6) return;

      if (!drag.active) {
        drag.active = true;
        suppressLibraryClickRef.current = true;
        setDraggingLibraryId(drag.libraryId);
      }

      event.preventDefault();
      const target = findDropTarget(event);
      setDropTargetId(isValidDropTarget(drag.libraryId, target) ? target : null);
    };

    const finishPointerDrag = (event: PointerEvent, cancelled: boolean) => {
      const drag = pointerDragRef.current;
      const pointerId = event.pointerId || 1;
      if (!drag || drag.pointerId !== pointerId) return;

      const target = drag.active && !cancelled ? findDropTarget(event) : null;
      const source = librariesRef.current.find((library) => library.id === drag.libraryId);
      if (source && isValidDropTarget(drag.libraryId, target)) {
        onChangeLibraryParentRef.current(source, target === "root" ? null : target);
      }
      if (drag.active) {
        suppressLibraryClickRef.current = true;
        window.setTimeout(() => {
          suppressLibraryClickRef.current = false;
        }, 0);
      }
      pointerDragRef.current = null;
      setDraggingLibraryId(null);
      setDropTargetId(null);
    };

    const handlePointerCancel = (event: PointerEvent) => finishPointerDrag(event, true);
    const handlePointerUp = (event: PointerEvent) => finishPointerDrag(event, false);

    document.addEventListener("pointermove", handlePointerMove, { passive: false });
    document.addEventListener("pointerup", handlePointerUp);
    document.addEventListener("pointercancel", handlePointerCancel);
    return () => {
      document.removeEventListener("pointermove", handlePointerMove);
      document.removeEventListener("pointerup", handlePointerUp);
      document.removeEventListener("pointercancel", handlePointerCancel);
    };
  }, []);

  const beginLibraryPointerDrag = (
    libraryId: number,
    event: React.PointerEvent<HTMLDivElement>,
  ) => {
    if (event.button !== undefined && event.button !== 0 && event.button !== -1) return;
    const target = event.target;
    if (
      target instanceof Element &&
      target.closest(".library-menu-trigger, .library-tree-expander, .library-context-menu")
    ) {
      return;
    }
    pointerDragRef.current = {
      libraryId,
      pointerId: event.pointerId || 1,
      startX: event.clientX,
      startY: event.clientY,
      active: false,
    };
  };

  const selectLibraryFromRow = (libraryId: number) => {
    if (suppressLibraryClickRef.current) {
      suppressLibraryClickRef.current = false;
      return;
    }
    onSelectLibrary(libraryId);
  };

  useEffect(() => {
    if (openLibraryMenuId === null && openCollectionMenuId === null) return undefined;

    const closeMenuOnOutsidePointer = (event: PointerEvent) => {
      const target = event.target;
      if (!(target instanceof Element)) return;
      if (
        target.closest(".library-context-menu") ||
        target.closest(".library-menu-trigger") ||
        target.closest(".collection-context-menu") ||
        target.closest(".collection-menu-trigger")
      ) {
        return;
      }
      setOpenLibraryMenuId(null);
      setOpenCollectionMenuId(null);
    };

    document.addEventListener("pointerdown", closeMenuOnOutsidePointer);
    return () => document.removeEventListener("pointerdown", closeMenuOnOutsidePointer);
  }, [openCollectionMenuId, openLibraryMenuId]);

  return (
    <aside className="left-panel" aria-label="图库与筛选" style={sidebarStyle}>
      <section
        className="sidebar-module sidebar-library-module"
        aria-labelledby="sidebar-library-title"
      >
        <div className="panel-titlebar">
          <strong id="sidebar-library-title">图库</strong>
          <div className="panel-titlebar-actions">
            <div className="sidebar-add-control">
              <button
                className="library-import-button"
                type="button"
                onClick={() => setAddMenuOpen((current) => !current)}
                aria-label="添加图库或收藏夹"
                aria-expanded={addMenuOpen}
              >
                <span>＋ 添加</span>
                <ChevronIcon width="11" height="11" />
              </button>
              {addMenuOpen ? (
                <div className="sidebar-add-menu" role="menu">
                  <button
                    type="button"
                    role="menuitem"
                    onClick={() => {
                      setAddMenuOpen(false);
                      onImportLibrary();
                    }}
                  >
                    <LibraryIcon width="14" height="14" />
                    <span>导入本地来源</span>
                  </button>
                  <button
                    type="button"
                    role="menuitem"
                    onClick={() => {
                      setAddMenuOpen(false);
                      setCreateCollectionOpen(true);
                    }}
                  >
                    <HeartFolderIcon width="14" height="14" />
                    <span>新建收藏夹</span>
                  </button>
                </div>
              ) : null}
            </div>
          </div>
        </div>

        {createCollectionOpen ? (
          <form
            className="sidebar-create-collection"
            onSubmit={(event) => {
              event.preventDefault();
              const name = newCollectionName.trim();
              if (!name) return;
              onCreateCollection(name, newCollectionParentId);
              setNewCollectionName("");
              setNewCollectionParentId(null);
              setCreateCollectionOpen(false);
            }}
          >
            <div className="sidebar-create-collection-row">
              <input
                value={newCollectionName}
                onChange={(event) => setNewCollectionName(event.target.value)}
                placeholder="收藏夹名称"
                maxLength={100}
                aria-label="收藏夹名称"
                autoFocus
              />
              <button type="submit" disabled={!newCollectionName.trim()}>
                创建
              </button>
              <button
                type="button"
                className="sidebar-create-collection-cancel"
                onClick={() => {
                  setCreateCollectionOpen(false);
                  setNewCollectionName("");
                  setNewCollectionParentId(null);
                }}
              >
                取消
              </button>
            </div>
            <label className="sidebar-create-collection-parent">
              <span>放入</span>
              <select
                value={newCollectionParentId ?? ""}
                onChange={(event) =>
                  setNewCollectionParentId(event.target.value ? Number(event.target.value) : null)
                }
              >
                <option value="">顶层收藏夹</option>
                {manualCollections.map((collection) => (
                  <option key={collection.id} value={collection.id}>
                    {collection.name}
                  </option>
                ))}
              </select>
            </label>
          </form>
        ) : null}

        <div className="sidebar-library-area">
          <div className="nav-list library-tree">
            <button
              type="button"
              className={allSourceActive ? "nav-row is-active" : "nav-row"}
              onClick={onSelectAll}
              aria-current={allSourceActive ? "page" : undefined}
              title="全部照片"
            >
              <BooksIcon width="15" height="15" />
              <span>全部照片</span>
            </button>
            {collectionNodes.map((node) => (
              <CollectionTreeNode
                key={`collection:${node.collection.id}`}
                node={node}
                depth={0}
                expanded={!collapsedCollectionIds.has(node.collection.id)}
                collapsedCollectionIds={collapsedCollectionIds}
                favoriteSourceActive={favoriteSourceActive}
                activeCollectionId={activeCollectionId}
                onToggle={(id) =>
                  setCollapsedCollectionIds((current) => {
                    const next = new Set(current);
                    if (next.has(id)) next.delete(id);
                    else next.add(id);
                    return next;
                  })
                }
                openCollectionMenuId={openCollectionMenuId}
                onOpenMenu={setOpenCollectionMenuId}
                onSelectFavorites={onSelectFavorites}
                onSelectCollection={onSelectCollection}
                onRenameCollection={onRenameCollection}
                onMoveCollection={onMoveCollection}
                onDeleteCollection={onDeleteCollection}
              />
            ))}
            {collectionNodes.length > 0 && sourceNodes.length > 0 ? (
              <div className="browse-node-divider">本地来源</div>
            ) : null}
            {sourceNodes.map((node) => (
              <LibraryTreeNode
                key={`source:${node.library.id}`}
                node={node}
                draggingLibraryId={draggingLibraryId}
                dropTargetId={dropTargetId}
                assetDropTargetLibraryId={assetDropTargetLibraryId}
                depth={0}
                expanded={!collapsedLibraryIds.has(node.library.id)}
                collapsedLibraryIds={collapsedLibraryIds}
                selectedLibraryId={selectedLibraryId}
                openLibraryMenuId={openLibraryMenuId}
                menuPortalRoot={libraryMenuPortalRoot}
                onToggle={(id) =>
                  setCollapsedLibraryIds((current) => {
                    const next = new Set(current);
                    if (next.has(id)) next.delete(id);
                    else next.add(id);
                    return next;
                  })
                }
                onOpenMenu={setOpenLibraryMenuId}
                onSelectLibrary={selectLibraryFromRow}
                onRescanLibrary={onRescanLibrary}
                onRelinkLibrary={onRelinkLibrary}
                isRelinkDisabled={isRelinkDisabled}
                onReanalyzeLibrary={onReanalyzeLibrary}
                isReanalysisDisabled={isReanalysisDisabled}
                onOpenLibrary={onOpenLibrary}
                onShowLibraryInfo={onShowLibraryInfo}
                onRemoveLibrary={onRemoveLibrary}
                onChangeLibraryParent={onChangeLibraryParent}
                onPointerDown={beginLibraryPointerDrag}
              />
            ))}
            {sourceNodes.length === 0 && collectionNodes.length === 0 ? (
              <span className="empty-nav-state">尚未导入图库</span>
            ) : null}
            <div
              className={
                draggingLibraryId === null
                  ? "library-root-drop-target"
                  : dropTargetId !== "root"
                    ? "library-root-drop-target is-dragging"
                    : "library-root-drop-target is-active is-drag-over"
              }
              data-library-root-drop="true"
            >
              拖到这里移出当前父图库
            </div>
          </div>
        </div>
      </section>

      <SidebarResizeHandle
        libraryPanelRatio={effectiveLibraryPanelRatio}
        onChange={onLibraryPanelRatioChange}
      />

      <section
        className="sidebar-module sidebar-filter-module"
        aria-labelledby="sidebar-filter-title"
      >
        <div className="sidebar-area-heading">
          <strong id="sidebar-filter-title">筛选</strong>
        </div>

        <div className="sidebar-filter-area">
          {!browseRootActive ? (
            <div className="sidebar-filter-empty" role="status">
              选择图库后可筛选
            </div>
          ) : (
            <>
              <section
                className="panel-section sidebar-tone-color-section"
                aria-labelledby="sidebar-tone-color-title"
              >
                <div className="panel-section-heading sidebar-tone-color-heading">
                  <span id="sidebar-tone-color-title">影调与颜色</span>
                  <button
                    type="button"
                    className="color-range-reset sidebar-tone-color-reset"
                    aria-label="重置影调与颜色筛选"
                    title="重置影调与颜色筛选"
                    disabled={!hasToneColorFilters(filter)}
                    onClick={() => onFilterChange(resetToneColorFilters(filter))}
                  >
                    重置
                  </button>
                </div>

                <div className="sidebar-filter-subsection">
                  <div className="sidebar-filter-subsection-heading">
                    <strong>颜色范围</strong>
                    {filter.colorHueCenter !== null && filter.colorHueWidth !== null ? (
                      <span>已设定</span>
                    ) : null}
                  </div>
                  <ColorRangeFilter
                    center={filter.colorHueCenter}
                    width={filter.colorHueWidth}
                    strictness={filter.colorHueStrictness}
                    onChange={(colorHueCenter, colorHueWidth) =>
                      onFilterChange({
                        ...filter,
                        colorCategories: [],
                        colorHueCenter,
                        colorHueWidth,
                      })
                    }
                    onStrictnessChange={(colorHueStrictness) =>
                      onFilterChange({ ...filter, colorHueStrictness })
                    }
                  />
                </div>

                <div className="sidebar-filter-subsection sidebar-tone-range-subsection">
                  <div className="sidebar-filter-subsection-heading">
                    <strong>影调范围</strong>
                  </div>
                  <div className="range-filters">
                    <RangePair
                      label="亮度"
                      minHint="最暗"
                      maxHint="最亮"
                      min={filter.brightnessMin}
                      max={filter.brightnessMax}
                      onChange={(brightnessMin, brightnessMax) =>
                        onFilterChange({ ...filter, brightnessMin, brightnessMax })
                      }
                    />
                    <RangePair
                      label="饱和度"
                      minHint="近灰阶"
                      maxHint="高彩"
                      min={filter.saturationMin}
                      max={filter.saturationMax}
                      onChange={(saturationMin, saturationMax) =>
                        onFilterChange({ ...filter, saturationMin, saturationMax })
                      }
                    />
                  </div>
                </div>
              </section>

              <SubjectFilterSection
                labels={subjectFilterOptions(catalog).map(({ value, label }) => ({
                  id: value,
                  displayName: label,
                }))}
                filter={filter}
                groups={currentSubjectCounts}
                onFilterChange={onFilterChange}
              />

              <PanelSection title="拍摄日期">
                <DateRangeFilter
                  from={filter.capturedFrom}
                  to={filter.capturedTo}
                  onChange={(capturedFrom, capturedTo) =>
                    onFilterChange({ ...filter, capturedFrom, capturedTo })
                  }
                />
              </PanelSection>

              <AdvancedPhotoFilters
                filter={filter}
                collections={collections}
                onFilterChange={onFilterChange}
              />

              <PanelSection
                title="拍摄参数"
                trailing={
                  captureMetadataSelectionCount > 0
                    ? String(captureMetadataSelectionCount)
                    : undefined
                }
                reserveTrailing
              >
                <CaptureMetadataFilter
                  query={query}
                  filter={filter}
                  refreshKey={refreshKey}
                  onFilterChange={onFilterChange}
                />
              </PanelSection>
            </>
          )}
        </div>
      </section>
    </aside>
  );
}

const SIDEBAR_LIBRARY_MIN_HEIGHT = 150;
const SIDEBAR_FILTER_MIN_HEIGHT = 180;
const SIDEBAR_RESIZE_STEP = 16;

function SidebarResizeHandle({
  libraryPanelRatio,
  onChange,
}: {
  libraryPanelRatio: number;
  onChange: (ratio: number) => void;
}) {
  const dragRef = useRef<{
    pointerId: number;
    startY: number;
    startRatio: number;
    availableHeight: number;
    minRatio: number;
    maxRatio: number;
  } | null>(null);

  const readLayout = (handle: HTMLElement) => {
    const panel = handle.closest<HTMLElement>(".left-panel");
    const library = panel?.querySelector<HTMLElement>(":scope > .sidebar-library-module");
    const filter = panel?.querySelector<HTMLElement>(":scope > .sidebar-filter-module");
    if (!panel || !library || !filter) return null;

    const libraryHeight = library.getBoundingClientRect().height;
    const filterHeight = filter.getBoundingClientRect().height;
    const availableHeight = libraryHeight + filterHeight;
    if (!Number.isFinite(availableHeight) || availableHeight <= 0) return null;

    const currentRatio = libraryHeight / availableHeight;
    const minRatio = Math.min(0.5, SIDEBAR_LIBRARY_MIN_HEIGHT / availableHeight);
    const maxRatio = Math.max(0.5, 1 - SIDEBAR_FILTER_MIN_HEIGHT / availableHeight);
    return {
      availableHeight,
      currentRatio,
      minRatio: Math.min(minRatio, maxRatio),
      maxRatio: Math.max(minRatio, maxRatio),
    };
  };

  const clampRatio = (ratio: number, minRatio: number, maxRatio: number) =>
    Math.max(minRatio, Math.min(maxRatio, ratio));

  useEffect(() => {
    const handlePointerMove = (event: PointerEvent) => {
      const drag = dragRef.current;
      if (!drag || drag.pointerId !== (event.pointerId || 1)) return;
      event.preventDefault();
      const clientY = Number.isFinite(event.clientY) ? event.clientY : drag.startY;
      const nextRatio =
        drag.startRatio + (clientY - drag.startY) / Math.max(1, drag.availableHeight);
      onChange(clampRatio(nextRatio, drag.minRatio, drag.maxRatio));
    };
    const finishPointerDrag = (event: PointerEvent) => {
      if (dragRef.current?.pointerId === (event.pointerId || 1)) dragRef.current = null;
    };

    document.addEventListener("pointermove", handlePointerMove, { passive: false });
    document.addEventListener("pointerup", finishPointerDrag);
    document.addEventListener("pointercancel", finishPointerDrag);
    return () => {
      document.removeEventListener("pointermove", handlePointerMove);
      document.removeEventListener("pointerup", finishPointerDrag);
      document.removeEventListener("pointercancel", finishPointerDrag);
    };
  }, [onChange]);

  const handleKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
    event.preventDefault();
    const layout = readLayout(event.currentTarget);
    if (!layout) return;
    const currentRatio = libraryPanelRatio;
    const nextRatio =
      currentRatio +
      (event.key === "ArrowDown" ? SIDEBAR_RESIZE_STEP : -SIDEBAR_RESIZE_STEP) /
        layout.availableHeight;
    onChange(clampRatio(nextRatio, layout.minRatio, layout.maxRatio));
  };

  const currentPercent = Math.round(libraryPanelRatio * 100);
  return (
    <div
      className="sidebar-vertical-resize-handle"
      role="separator"
      aria-label="调整图库与筛选高度"
      aria-orientation="horizontal"
      aria-valuemin={15}
      aria-valuemax={85}
      aria-valuenow={currentPercent}
      aria-valuetext={`图库 ${currentPercent}%，筛选 ${100 - currentPercent}%`}
      tabIndex={0}
      onKeyDown={handleKeyDown}
      onPointerDown={(event) => {
        event.preventDefault();
        const layout = readLayout(event.currentTarget);
        if (!layout) return;
        dragRef.current = {
          pointerId: event.pointerId || 1,
          startY: Number.isFinite(event.clientY) ? event.clientY : 0,
          startRatio: layout.currentRatio,
          availableHeight: layout.availableHeight,
          minRatio: layout.minRatio,
          maxRatio: layout.maxRatio,
        };
        event.currentTarget.setPointerCapture?.(event.pointerId);
      }}
    />
  );
}

interface LibraryTreeNodeData {
  library: LibrarySummary;
  children: LibraryTreeNodeData[];
}

function buildLibraryTree(libraries: LibrarySummary[]): LibraryTreeNodeData[] {
  const nodes = new Map<number, LibraryTreeNodeData>();
  for (const library of libraries) nodes.set(library.id, { library, children: [] });

  const roots: LibraryTreeNodeData[] = [];
  for (const node of nodes.values()) {
    const parent =
      node.library.parentLibraryId === null ? null : nodes.get(node.library.parentLibraryId);
    if (parent && parent.library.id !== node.library.id) parent.children.push(node);
    else roots.push(node);
  }

  const sortNodes = (items: LibraryTreeNodeData[]) => {
    items.sort(
      (left, right) =>
        left.library.displayOrder - right.library.displayOrder ||
        left.library.name.localeCompare(right.library.name, "zh-CN"),
    );
    for (const item of items) sortNodes(item.children);
  };
  sortNodes(roots);
  return roots;
}

function browseSourceNodeToLibraryTreeNode(
  node: Extract<BrowseNode, { kind: "source" }>,
): LibraryTreeNodeData {
  return {
    library: node.library,
    children: node.children
      .filter((child): child is Extract<BrowseNode, { kind: "source" }> => child.kind === "source")
      .map(browseSourceNodeToLibraryTreeNode),
  };
}

type CollectionBrowseNode = Extract<BrowseNode, { kind: "collection" }>;

function buildCollectionNodesFromSummaries(
  collections: CollectionSummary[],
): CollectionBrowseNode[] {
  const knownIds = new Set(collections.map((collection) => collection.id));
  const build = (parentId: number | null, seen: Set<number>): CollectionBrowseNode[] =>
    collections
      .filter((collection) => {
        const parent = collection.parentCollectionId;
        // A parent row that no longer exists would otherwise hide the collection.
        const effectiveParent = parent !== null && knownIds.has(parent) ? parent : null;
        return effectiveParent === parentId && !seen.has(collection.id);
      })
      .sort((left, right) => {
        const leftSystem = left.systemKey === "default_favorites" ? 0 : 1;
        const rightSystem = right.systemKey === "default_favorites" ? 0 : 1;
        if (leftSystem !== rightSystem) return leftSystem - rightSystem;
        if (left.displayOrder !== right.displayOrder) return left.displayOrder - right.displayOrder;
        const leftName = left.name.toLowerCase();
        const rightName = right.name.toLowerCase();
        if (leftName !== rightName) return leftName < rightName ? -1 : 1;
        return left.id - right.id;
      })
      .map((collection) => {
        const nextSeen = new Set(seen);
        nextSeen.add(collection.id);
        return {
          kind: "collection" as const,
          collection,
          children: build(collection.id, nextSeen),
        };
      });
  return build(null, new Set());
}

interface PointerDragState {
  libraryId: number;
  pointerId: number;
  startX: number;
  startY: number;
  active: boolean;
}

function canDropLibrary(
  sourceLibraryId: number,
  targetLibraryId: number,
  libraries: LibrarySummary[],
): boolean {
  if (sourceLibraryId === targetLibraryId) return false;
  const byId = new Map(libraries.map((library) => [library.id, library]));
  let current: number | null = targetLibraryId;
  while (current !== null) {
    if (current === sourceLibraryId) return false;
    current = byId.get(current)?.parentLibraryId ?? null;
  }
  return byId.has(sourceLibraryId) && byId.has(targetLibraryId);
}

function CollectionTreeNode({
  node,
  depth,
  expanded,
  collapsedCollectionIds,
  favoriteSourceActive,
  activeCollectionId,
  onToggle,
  openCollectionMenuId,
  onOpenMenu,
  onSelectFavorites,
  onSelectCollection,
  onRenameCollection,
  onMoveCollection,
  onDeleteCollection,
}: {
  node: Extract<BrowseNode, { kind: "collection" }>;
  depth: number;
  expanded: boolean;
  collapsedCollectionIds: Set<number>;
  favoriteSourceActive: boolean;
  activeCollectionId: number | null;
  onToggle: (id: number) => void;
  openCollectionMenuId: number | null;
  onOpenMenu: (id: number | null) => void;
  onSelectFavorites: () => void;
  onSelectCollection: (collectionId: number) => void;
  onRenameCollection: (collection: CollectionSummary) => void;
  onMoveCollection: (collection: CollectionSummary) => void;
  onDeleteCollection: (collection: CollectionSummary, hasChildren: boolean) => void;
}) {
  const { collection } = node;
  const isDefaultFavorites = collection.systemKey === "default_favorites";
  const isActive = isDefaultFavorites ? favoriteSourceActive : activeCollectionId === collection.id;
  const menuOpen = openCollectionMenuId === collection.id;
  const label = collection.name || "未命名收藏夹";
  return (
    <>
      <div
        className={`library-tree-row browse-collection-row${isActive ? " is-active" : ""}`}
        style={{ paddingLeft: `${8 + depth * 14}px` }}
        data-browse-collection-id={collection.id}
      >
        <button
          type="button"
          className={`library-tree-expander${expanded ? " is-expanded" : ""}`}
          onClick={() => onToggle(collection.id)}
          aria-label={expanded ? `折叠 ${label}` : `展开 ${label}`}
          aria-expanded={node.children.length > 0 ? expanded : undefined}
          disabled={!node.children.length}
        >
          <ChevronIcon width="11" height="11" />
        </button>
        <button
          type="button"
          className={isActive ? "nav-row is-active" : "nav-row"}
          onClick={() =>
            isDefaultFavorites ? onSelectFavorites() : onSelectCollection(collection.id)
          }
          title={isDefaultFavorites ? "默认收藏" : collection.name}
        >
          {isDefaultFavorites ? (
            <HeartFolderIcon width="15" height="15" />
          ) : (
            <FolderIcon width="15" height="15" />
          )}
          <span>{label}</span>
          <small>{collection.assetCount}</small>
        </button>
        {!isDefaultFavorites ? (
          <>
            <button
              type="button"
              className="collection-menu-trigger"
              aria-label={label + "收藏夹菜单"}
              aria-expanded={menuOpen}
              onClick={(event) => {
                event.stopPropagation();
                onOpenMenu(menuOpen ? null : collection.id);
              }}
            >
              …
            </button>
            {menuOpen ? (
              <div className="collection-context-menu" role="menu">
                <button
                  type="button"
                  onClick={() => {
                    onOpenMenu(null);
                    onRenameCollection(collection);
                  }}
                >
                  重命名
                </button>
                <button
                  type="button"
                  onClick={() => {
                    onOpenMenu(null);
                    onMoveCollection(collection);
                  }}
                >
                  移动收藏夹
                </button>
                <button
                  type="button"
                  className="danger-action"
                  onClick={() => {
                    onOpenMenu(null);
                    onDeleteCollection(collection, node.children.length > 0);
                  }}
                >
                  删除收藏夹
                </button>
              </div>
            ) : null}
          </>
        ) : (
          <span className="collection-menu-reservation" aria-hidden="true" />
        )}
      </div>
      {expanded
        ? node.children
            .filter(
              (child): child is Extract<BrowseNode, { kind: "collection" }> =>
                child.kind === "collection",
            )
            .map((child) => (
              <CollectionTreeNode
                key={`collection:${child.collection.id}`}
                node={child}
                depth={depth + 1}
                expanded={!collapsedCollectionIds.has(child.collection.id)}
                collapsedCollectionIds={collapsedCollectionIds}
                favoriteSourceActive={favoriteSourceActive}
                activeCollectionId={activeCollectionId}
                onToggle={onToggle}
                openCollectionMenuId={openCollectionMenuId}
                onOpenMenu={onOpenMenu}
                onSelectFavorites={onSelectFavorites}
                onSelectCollection={onSelectCollection}
                onRenameCollection={onRenameCollection}
                onMoveCollection={onMoveCollection}
                onDeleteCollection={onDeleteCollection}
              />
            ))
        : null}
    </>
  );
}

function LibraryTreeNode({
  node,
  draggingLibraryId,
  dropTargetId,
  assetDropTargetLibraryId,
  depth,
  expanded,
  collapsedLibraryIds,
  selectedLibraryId,
  openLibraryMenuId,
  menuPortalRoot,
  onToggle,
  onOpenMenu,
  onSelectLibrary,
  onRescanLibrary,
  onRelinkLibrary,
  isRelinkDisabled,
  onReanalyzeLibrary,
  isReanalysisDisabled,
  onOpenLibrary,
  onShowLibraryInfo,
  onRemoveLibrary,
  onChangeLibraryParent,
  onPointerDown,
}: {
  node: LibraryTreeNodeData;
  draggingLibraryId: number | null;
  dropTargetId: number | "root" | null;
  assetDropTargetLibraryId: number | null;
  depth: number;
  expanded: boolean;
  collapsedLibraryIds: Set<number>;
  selectedLibraryId: number | null;
  openLibraryMenuId: number | null;
  menuPortalRoot: HTMLElement | null;
  onToggle: (id: number) => void;
  onOpenMenu: (id: number | null) => void;
  onSelectLibrary: (id: number) => void;
  onRescanLibrary: (library: LibrarySummary) => void;
  onRelinkLibrary: (library: LibrarySummary) => void;
  isRelinkDisabled: boolean;
  onReanalyzeLibrary: (library: LibrarySummary) => void;
  isReanalysisDisabled: (library: LibrarySummary) => boolean;
  onOpenLibrary: (library: LibrarySummary) => void;
  onShowLibraryInfo: (library: LibrarySummary) => void;
  onRemoveLibrary: (library: LibrarySummary) => void;
  onChangeLibraryParent: (library: LibrarySummary, parentLibraryId: number | null) => void;
  onPointerDown: (libraryId: number, event: React.PointerEvent<HTMLDivElement>) => void;
}) {
  const { library } = node;
  const menuOpen = openLibraryMenuId === library.id;
  const menuTriggerRef = useRef<HTMLButtonElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const focusMenuOnOpenRef = useRef(false);
  const [menuPosition, setMenuPosition] = useState<LibraryMenuPosition | null>(null);
  const label = library.name || library.sourcePath;
  const rowClassName = [
    "library-tree-row",
    library.id === dropTargetId ? "is-drag-over" : "",
    library.id === assetDropTargetLibraryId ? "is-asset-drag-over" : "",
    library.id === draggingLibraryId ? "is-dragging" : "",
  ]
    .filter(Boolean)
    .join(" ");

  const updateMenuPosition = useCallback(() => {
    if (!menuOpen) return;
    const trigger = menuTriggerRef.current;
    const menu = menuRef.current;
    if (!trigger || !menu) return;

    const triggerRect = trigger.getBoundingClientRect();
    const libraryAreaRect = trigger
      .closest<HTMLElement>(".sidebar-library-area")
      ?.getBoundingClientRect();
    if (
      triggerRect.height > 0 &&
      ((libraryAreaRect &&
        libraryAreaRect.height > 0 &&
        (triggerRect.bottom <= libraryAreaRect.top || triggerRect.top >= libraryAreaRect.bottom)) ||
        triggerRect.bottom <= 0 ||
        triggerRect.top >= window.innerHeight)
    ) {
      onOpenMenu(null);
      return;
    }

    const viewportWidth = window.innerWidth || document.documentElement.clientWidth;
    const viewportHeight = window.innerHeight || document.documentElement.clientHeight;
    if (viewportWidth <= 0 || viewportHeight <= 0) return;

    const menuRect = menu.getBoundingClientRect();
    const width =
      menuRect.width ||
      menu.offsetWidth ||
      Math.min(210, viewportWidth - LIBRARY_MENU_VIEWPORT_MARGIN * 2);
    const measuredHeight =
      menuRect.height ||
      menu.offsetHeight ||
      menu.scrollHeight ||
      menu.querySelectorAll("button").length * 34 + 12;
    const height = Math.min(
      measuredHeight,
      Math.max(0, viewportHeight - LIBRARY_MENU_VIEWPORT_MARGIN * 2),
    );
    const maximumLeft = Math.max(
      LIBRARY_MENU_VIEWPORT_MARGIN,
      viewportWidth - LIBRARY_MENU_VIEWPORT_MARGIN - width,
    );
    const left = clampPosition(
      triggerRect.right - width,
      LIBRARY_MENU_VIEWPORT_MARGIN,
      maximumLeft,
    );
    const maximumTop = Math.max(
      LIBRARY_MENU_VIEWPORT_MARGIN,
      viewportHeight - LIBRARY_MENU_VIEWPORT_MARGIN - height,
    );
    const panelTop = Math.max(
      LIBRARY_MENU_VIEWPORT_MARGIN,
      libraryAreaRect?.top ?? LIBRARY_MENU_VIEWPORT_MARGIN,
    );
    const panelBottom = Math.min(
      viewportHeight - LIBRARY_MENU_VIEWPORT_MARGIN,
      libraryAreaRect?.bottom ?? viewportHeight - LIBRARY_MENU_VIEWPORT_MARGIN,
    );
    const gap = LIBRARY_MENU_ANCHOR_GAP;
    const panelBelowSpace = panelBottom - triggerRect.bottom - gap;
    const panelAboveSpace = triggerRect.top - panelTop - gap;
    const viewportBelowSpace =
      viewportHeight - LIBRARY_MENU_VIEWPORT_MARGIN - triggerRect.bottom - gap;
    const viewportAboveSpace = triggerRect.top - LIBRARY_MENU_VIEWPORT_MARGIN - gap;

    let top: number;
    if (panelBelowSpace >= height) {
      top = triggerRect.bottom + gap;
    } else if (panelAboveSpace >= height) {
      top = triggerRect.top - height - gap;
    } else if (viewportBelowSpace >= height) {
      top = triggerRect.bottom + gap;
    } else if (viewportAboveSpace >= height) {
      top = triggerRect.top - height - gap;
    } else {
      top = clampPosition(triggerRect.bottom + gap, LIBRARY_MENU_VIEWPORT_MARGIN, maximumTop);
    }

    const nextPosition = {
      left,
      top: clampPosition(top, LIBRARY_MENU_VIEWPORT_MARGIN, maximumTop),
    };
    setMenuPosition((current) =>
      current?.left === nextPosition.left && current.top === nextPosition.top
        ? current
        : nextPosition,
    );
  }, [menuOpen, onOpenMenu]);

  useLayoutEffect(() => {
    if (!menuOpen || !menuPortalRoot) return undefined;

    updateMenuPosition();
    const reposition = () => updateMenuPosition();
    window.addEventListener("resize", reposition);
    document.addEventListener("scroll", reposition, true);
    return () => {
      window.removeEventListener("resize", reposition);
      document.removeEventListener("scroll", reposition, true);
    };
  }, [menuOpen, menuPortalRoot, updateMenuPosition]);

  useLayoutEffect(() => {
    if (!menuOpen || !menuPosition || !focusMenuOnOpenRef.current) return;
    menuRef.current
      ?.querySelector<HTMLButtonElement>("button:not(:disabled)")
      ?.focus({ preventScroll: true });
    focusMenuOnOpenRef.current = false;
  }, [menuOpen, menuPosition]);

  useEffect(() => {
    if (!menuOpen) return undefined;
    const handleKeyDown = (event: globalThis.KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || event.isComposing) return;
      event.preventDefault();
      event.stopPropagation();
      menuTriggerRef.current?.focus({ preventScroll: true });
      setMenuPosition(null);
      onOpenMenu(null);
    };
    document.addEventListener("keydown", handleKeyDown);
    return () => document.removeEventListener("keydown", handleKeyDown);
  }, [menuOpen, onOpenMenu]);

  return (
    <>
      <div
        className={rowClassName}
        style={{ paddingLeft: `${8 + depth * 14}px` }}
        data-library-drop-id={library.id}
        onPointerDown={(event) => onPointerDown(library.id, event)}
        onContextMenu={(event) => {
          event.preventDefault();
          setMenuPosition(null);
          onOpenMenu(library.id);
        }}
      >
        <button
          type="button"
          className={
            node.children.length > 0
              ? `library-tree-expander${expanded ? " is-expanded" : ""}`
              : "library-tree-expander"
          }
          onClick={() => onToggle(library.id)}
          aria-label={expanded ? `折叠 ${label}` : `展开 ${label}`}
          aria-expanded={node.children.length > 0 ? expanded : undefined}
          disabled={!node.children.length}
        >
          <ChevronIcon width="11" height="11" />
        </button>
        <button
          type="button"
          className={library.id === selectedLibraryId ? "nav-row is-active" : "nav-row"}
          onClick={() => onSelectLibrary(library.id)}
          title={library.sourcePath}
        >
          <LibraryIcon width="15" height="15" />
          <span>{library.status === "unavailable" ? `${label}（位置不可用）` : label}</span>
          <small>{library.presentCount}</small>
        </button>
        <button
          type="button"
          className="library-menu-trigger"
          ref={menuTriggerRef}
          aria-label={`${label}图库菜单`}
          aria-expanded={menuOpen}
          onClick={(event) => {
            event.stopPropagation();
            if (!menuOpen) setMenuPosition(null);
            focusMenuOnOpenRef.current = !menuOpen && event.detail === 0;
            onOpenMenu(menuOpen ? null : library.id);
          }}
        >
          …
        </button>
        {menuOpen && menuPortalRoot
          ? createPortal(
              <div
                className="library-context-menu"
                ref={menuRef}
                role="menu"
                style={{
                  left: `${menuPosition?.left ?? 0}px`,
                  top: `${menuPosition?.top ?? 0}px`,
                  visibility: menuPosition ? "visible" : "hidden",
                }}
              >
                <button
                  type="button"
                  onClick={() => {
                    onOpenMenu(null);
                    onRescanLibrary(library);
                  }}
                >
                  重新扫描
                </button>
                <button
                  type="button"
                  disabled={isRelinkDisabled}
                  onClick={() => {
                    onOpenMenu(null);
                    onRelinkLibrary(library);
                  }}
                >
                  更改图库地址…
                </button>
                {library.sourcePath.trim() ? (
                  <button
                    type="button"
                    disabled={isReanalysisDisabled(library)}
                    onClick={() => {
                      onOpenMenu(null);
                      onReanalyzeLibrary(library);
                    }}
                  >
                    重新分析图库…
                  </button>
                ) : null}
                <button
                  type="button"
                  onClick={() => {
                    onOpenMenu(null);
                    onOpenLibrary(library);
                  }}
                >
                  在资源管理器中显示
                </button>
                <button
                  type="button"
                  onClick={() => {
                    onOpenMenu(null);
                    onShowLibraryInfo(library);
                  }}
                >
                  图库信息
                </button>
                <button
                  type="button"
                  disabled={library.parentLibraryId === null}
                  onClick={() => {
                    onOpenMenu(null);
                    onChangeLibraryParent(library, null);
                  }}
                >
                  移出当前父图库
                </button>
                <button
                  type="button"
                  className="danger-action"
                  onClick={() => {
                    onOpenMenu(null);
                    onRemoveLibrary(library);
                  }}
                >
                  从图库移除
                </button>
              </div>,
              menuPortalRoot,
            )
          : null}
      </div>
      {expanded
        ? node.children.map((child) => (
            <LibraryTreeNode
              key={child.library.id}
              node={child}
              draggingLibraryId={draggingLibraryId}
              dropTargetId={dropTargetId}
              assetDropTargetLibraryId={assetDropTargetLibraryId}
              depth={depth + 1}
              expanded={!collapsedLibraryIds.has(child.library.id)}
              collapsedLibraryIds={collapsedLibraryIds}
              selectedLibraryId={selectedLibraryId}
              openLibraryMenuId={openLibraryMenuId}
              menuPortalRoot={menuPortalRoot}
              onToggle={onToggle}
              onOpenMenu={onOpenMenu}
              onSelectLibrary={onSelectLibrary}
              onRescanLibrary={onRescanLibrary}
              onRelinkLibrary={onRelinkLibrary}
              isRelinkDisabled={isRelinkDisabled}
              onReanalyzeLibrary={onReanalyzeLibrary}
              isReanalysisDisabled={isReanalysisDisabled}
              onOpenLibrary={onOpenLibrary}
              onShowLibraryInfo={onShowLibraryInfo}
              onRemoveLibrary={onRemoveLibrary}
              onChangeLibraryParent={onChangeLibraryParent}
              onPointerDown={onPointerDown}
            />
          ))
        : null}
    </>
  );
}

function PanelSection({
  title,
  trailing,
  reserveTrailing = false,
  children,
}: {
  title: string;
  trailing?: string;
  reserveTrailing?: boolean;
  children: React.ReactNode;
}) {
  return (
    <section className="panel-section">
      <div className="panel-section-heading">
        <span>{title}</span>
        {trailing || reserveTrailing ? (
          <small className={trailing ? undefined : "is-placeholder"} aria-hidden={!trailing}>
            {trailing ?? "0"}
          </small>
        ) : null}
      </div>
      {children}
    </section>
  );
}

function SubjectFilterSection({
  labels,
  filter,
  groups,
  onFilterChange,
}: {
  labels: Array<Pick<SemanticLabelDescriptor, "id" | "displayName">>;
  filter: AssetFilter;
  groups: SemanticGroupSummary[];
  onFilterChange: (filter: AssetFilter) => void;
}) {
  const selectedValues = [...new Set(filter.auxiliaryTags.map(canonicalSubjectFilterValue))];
  const excludedValues = [
    ...new Set((filter.excludedAuxiliaryTags ?? []).map(canonicalSubjectFilterValue)),
  ];
  const [mode, setMode] = useState<"include" | "exclude">("include");
  const labelName = (id: string) => labels.find((label) => label.id === id)?.displayName ?? id;

  const renderChip = (label: Pick<SemanticLabelDescriptor, "id" | "displayName">) => {
    const included = selectedValues.includes(label.id);
    const excluded = excludedValues.includes(label.id);
    const active = mode === "include" ? included : excluded;
    const count = groups.find((group) => group.labelId === label.id)?.assetCount;
    return (
      <button
        type="button"
        className={`filter-chip${active ? " is-active" : ""}${mode === "exclude" && active ? " is-excluded" : ""}`}
        key={label.id}
        aria-pressed={active}
        onClick={() =>
          onFilterChange(
            mode === "include"
              ? {
                  ...filter,
                  auxiliaryTags: toggleValue(selectedValues, label.id),
                  excludedAuxiliaryTags: excludedValues.filter((id) => id !== label.id),
                }
              : {
                  ...filter,
                  excludedAuxiliaryTags: toggleValue(excludedValues, label.id),
                  auxiliaryTags: selectedValues.filter((id) => id !== label.id),
                },
          )
        }
      >
        {label.displayName}
        {mode === "include" && excluded
          ? "（排除）"
          : mode === "exclude" && included
            ? "（包含）"
            : ""}
        {count !== undefined ? <small>{count}</small> : null}
      </button>
    );
  };

  return (
    <PanelSection
      title="主体"
      trailing={
        selectedValues.length + excludedValues.length
          ? `${selectedValues.length + excludedValues.length}`
          : undefined
      }
      reserveTrailing
    >
      <div className="sidebar-subject-mode" role="group" aria-label="主体筛选方式">
        <button
          type="button"
          className={mode === "include" ? "is-active" : ""}
          aria-pressed={mode === "include"}
          onClick={() => setMode("include")}
        >
          包含
        </button>
        <button
          type="button"
          className={mode === "exclude" ? "is-active" : ""}
          aria-pressed={mode === "exclude"}
          onClick={() => setMode("exclude")}
        >
          排除
        </button>
      </div>
      {excludedValues.length > 0 ? (
        <div className="sidebar-subject-exclusions" aria-label="已排除主体">
          {excludedValues.map((id) => (
            <button
              key={id}
              type="button"
              className="filter-chip is-excluded"
              aria-label={`移除排除 ${labelName(id)}`}
              onClick={() =>
                onFilterChange({
                  ...filter,
                  excludedAuxiliaryTags: excludedValues.filter((value) => value !== id),
                })
              }
            >
              排除 {labelName(id)} ×
            </button>
          ))}
        </div>
      ) : null}
      <div
        className="chip-grid"
        role="group"
        aria-label={mode === "include" ? "按主体筛选" : "排除主体筛选"}
      >
        {labels.map(renderChip)}
      </div>
      {mode === "include" && selectedValues.length > 1 ? (
        <div className="match-mode" role="group" aria-label="主体标签匹配方式">
          <button
            type="button"
            className={filter.semanticMatch === "any" ? "is-active" : ""}
            aria-pressed={filter.semanticMatch === "any"}
            onClick={() => onFilterChange({ ...filter, semanticMatch: "any" })}
          >
            任一标签
          </button>
          <button
            type="button"
            className={filter.semanticMatch === "all" ? "is-active" : ""}
            aria-pressed={filter.semanticMatch === "all"}
            onClick={() => onFilterChange({ ...filter, semanticMatch: "all" })}
          >
            同时包含
          </button>
        </div>
      ) : null}
    </PanelSection>
  );
}

function toggleValue<T>(values: T[], value: T) {
  return values.includes(value) ? values.filter((item) => item !== value) : [...values, value];
}

const DATE_PRESETS = [
  { id: "today", label: "今天" },
  { id: "last7", label: "近 7 天" },
  { id: "last30", label: "近 30 天" },
  { id: "thisMonth", label: "本月" },
  { id: "thisYear", label: "今年" },
] as const;

type DatePresetId = (typeof DATE_PRESETS)[number]["id"];

const WEEKDAY_LABELS = ["一", "二", "三", "四", "五", "六", "日"];

function padDatePart(value: number) {
  return String(value).padStart(2, "0");
}

function toDateValue(date: Date) {
  return `${date.getFullYear()}-${padDatePart(date.getMonth() + 1)}-${padDatePart(date.getDate())}`;
}

function parseDateValue(value: string) {
  const [year, month, day] = value.split("-").map(Number);
  return new Date(year, (month || 1) - 1, day || 1);
}

function startOfDay(date: Date) {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate());
}

function startOfMonth(date: Date) {
  return new Date(date.getFullYear(), date.getMonth(), 1);
}

function addDays(date: Date, days: number) {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate() + days);
}

/** Every preset ends today: a photo filter never needs to reach into the future. */
function presetRange(id: DatePresetId): [string, string] {
  const today = startOfDay(new Date());
  switch (id) {
    case "today":
      return [toDateValue(today), toDateValue(today)];
    case "last7":
      return [toDateValue(addDays(today, -6)), toDateValue(today)];
    case "last30":
      return [toDateValue(addDays(today, -29)), toDateValue(today)];
    case "thisMonth":
      return [toDateValue(startOfMonth(today)), toDateValue(today)];
    case "thisYear":
      return [toDateValue(new Date(today.getFullYear(), 0, 1)), toDateValue(today)];
  }
}

function matchPreset(fromDate: string, toDate: string): DatePresetId | null {
  if (!fromDate && !toDate) return null;
  for (const preset of DATE_PRESETS) {
    const [presetFrom, presetTo] = presetRange(preset.id);
    if (presetFrom === fromDate && presetTo === toDate) return preset.id;
  }
  return null;
}

interface CalendarDay {
  value: string;
  day: number;
  outside: boolean;
}

/** Monday-first grid, padded to whole weeks so the month never changes height. */
function buildMonthGrid(month: Date): CalendarDay[] {
  const first = startOfMonth(month);
  const leading = (first.getDay() + 6) % 7;
  const daysInMonth = new Date(month.getFullYear(), month.getMonth() + 1, 0).getDate();
  const total = Math.ceil((leading + daysInMonth) / 7) * 7;
  const days: CalendarDay[] = [];
  for (let index = 0; index < total; index += 1) {
    const date = addDays(first, index - leading);
    days.push({
      value: toDateValue(date),
      day: date.getDate(),
      outside: date.getMonth() !== month.getMonth(),
    });
  }
  return days;
}

function formatDayLabel(value: string) {
  const date = parseDateValue(value);
  return `${date.getFullYear()}年${date.getMonth() + 1}月${date.getDate()}日`;
}

function DateRangeFilter({
  from,
  to,
  onChange,
}: {
  from: string | null;
  to: string | null;
  onChange: (from: string | null, to: string | null) => void;
}) {
  const fromDate = from?.slice(0, 10) ?? "";
  const toDate = to?.slice(0, 10) ?? "";
  const activePreset = matchPreset(fromDate, toDate);
  const [isCustomOpen, setIsCustomOpen] = useState(false);
  const [viewMonth, setViewMonth] = useState(() =>
    startOfMonth(fromDate ? parseDateValue(fromDate) : new Date()),
  );

  // Adjust state during render so the calendar follows a range that changed
  // outside it (preset, native input, restored filter) without an effect.
  const [syncedFrom, setSyncedFrom] = useState(fromDate);
  if (syncedFrom !== fromDate) {
    setSyncedFrom(fromDate);
    if (fromDate) setViewMonth(startOfMonth(parseDateValue(fromDate)));
  }

  const todayValue = toDateValue(startOfDay(new Date()));
  const days = buildMonthGrid(viewMonth);
  const hasRange = Boolean(fromDate || toDate);

  const handleDayClick = (value: string) => {
    if (!fromDate || (fromDate && toDate)) {
      onChange(value, null);
      return;
    }
    if (value < fromDate) {
      onChange(value, null);
      return;
    }
    onChange(fromDate, value);
  };

  return (
    <div className="date-range-filter">
      <div className="chip-grid three" role="group" aria-label="快捷日期范围">
        {DATE_PRESETS.map((preset) => (
          <button
            key={preset.id}
            type="button"
            className={`filter-chip${activePreset === preset.id ? " is-active" : ""}`}
            aria-pressed={activePreset === preset.id}
            onClick={() => {
              const [presetFrom, presetTo] = presetRange(preset.id);
              setIsCustomOpen(false);
              onChange(presetFrom, presetTo);
            }}
          >
            {preset.label}
          </button>
        ))}
        <button
          type="button"
          className={`filter-chip${hasRange && !activePreset ? " is-active" : ""}`}
          aria-pressed={hasRange && !activePreset}
          aria-expanded={isCustomOpen}
          onClick={() => setIsCustomOpen((open) => !open)}
        >
          自定义
        </button>
      </div>

      {isCustomOpen ? (
        <div className="date-range-calendar">
          <div className="date-range-calendar-header">
            <button
              type="button"
              className="date-range-month-step"
              aria-label="上一个月"
              onClick={() =>
                setViewMonth((month) => new Date(month.getFullYear(), month.getMonth() - 1, 1))
              }
            >
              ‹
            </button>
            <span className="date-range-month-label">
              {`${viewMonth.getFullYear()}年${viewMonth.getMonth() + 1}月`}
            </span>
            <button
              type="button"
              className="date-range-month-step"
              aria-label="下一个月"
              onClick={() =>
                setViewMonth((month) => new Date(month.getFullYear(), month.getMonth() + 1, 1))
              }
            >
              ›
            </button>
          </div>
          <div className="date-range-weekdays" aria-hidden="true">
            {WEEKDAY_LABELS.map((label) => (
              <span key={label}>{label}</span>
            ))}
          </div>
          <div className="date-range-days">
            {days.map((day) => {
              const isStart = day.value === fromDate;
              const isEnd = day.value === toDate;
              const isInRange = Boolean(
                fromDate && toDate && day.value > fromDate && day.value < toDate,
              );
              const classNames = ["date-range-day"];
              if (day.outside) classNames.push("is-outside");
              if (isStart) classNames.push("is-start");
              if (isEnd) classNames.push("is-end");
              if (isInRange) classNames.push("is-in-range");
              if (day.value === todayValue) classNames.push("is-today");
              return (
                <button
                  key={day.value}
                  type="button"
                  className={classNames.join(" ")}
                  aria-label={formatDayLabel(day.value)}
                  aria-pressed={isStart || isEnd}
                  onClick={() => handleDayClick(day.value)}
                >
                  {day.day}
                </button>
              );
            })}
          </div>
          <p className="date-range-hint">
            {fromDate && !toDate
              ? "再点一天作为结束日期"
              : fromDate && toDate
                ? "点一天重新选择范围"
                : "点一天作为开始日期"}
          </p>
          <div className="date-range-fields">
            <label>
              <span>从</span>
              <input
                type="date"
                aria-label="拍摄日期开始"
                value={fromDate}
                max={toDate || undefined}
                onChange={(event) => onChange(event.target.value || null, to)}
              />
            </label>
            <span className="date-range-separator">至</span>
            <label>
              <span>到</span>
              <input
                type="date"
                aria-label="拍摄日期结束"
                value={toDate}
                min={fromDate || undefined}
                onChange={(event) => onChange(from, event.target.value || null)}
              />
            </label>
          </div>
        </div>
      ) : null}

      {hasRange && !isCustomOpen ? (
        <div className="date-range-fields" aria-label="本地日期范围">
          <label>
            <span>从</span>
            <input
              type="date"
              aria-label="拍摄日期开始"
              value={fromDate}
              max={toDate || undefined}
              onChange={(event) => onChange(event.target.value || null, to)}
            />
          </label>
          <span className="date-range-separator">至</span>
          <label>
            <span>到</span>
            <input
              type="date"
              aria-label="拍摄日期结束"
              value={toDate}
              min={fromDate || undefined}
              onChange={(event) => onChange(from, event.target.value || null)}
            />
          </label>
          <small className="date-range-local-hint">按本地日期</small>
        </div>
      ) : null}

      {hasRange ? (
        <div className="date-range-footer">
          <span>{`${formatDateValue(fromDate, "最早")} — ${formatDateValue(toDate, "最近")}`}</span>
          <button type="button" onClick={() => onChange(null, null)}>
            清除
          </button>
        </div>
      ) : null}
    </div>
  );
}

function formatDateValue(value: string, fallback: string) {
  return value ? value.replace(/-/g, "/") : fallback;
}
