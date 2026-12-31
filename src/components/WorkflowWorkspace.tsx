import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import {
  addAssetsToCollection,
  chooseEditedCopyTarget,
  createCollection,
  deleteCollection,
  executeEditExport,
  executeEditRollback,
  fetchCollection,
  fetchCollections,
  fetchDuplicateGroups,
  fetchFavoriteAssets,
  fetchPreview,
  fetchSimilarAssetSearch,
  fetchSimilarityClusters,
  fetchThumbnail,
  previewEditExport,
  previewEditRollback,
  removeAssetsFromCollection,
  renderEditPreview,
  searchLocalImages,
  setAssetFavorite,
} from "../api";
import {
  emptyEditRecipe,
  type AssetListItem,
  type CollectionDetail,
  type CollectionSummary,
  type DuplicateGroup,
  type EditExportPlan,
  type EditExportResult,
  type EditRecipe,
  type EditRollbackPlan,
  type LocalSearchResponse,
  MANUAL_COLOR_LABEL_OPTIONS,
  type AssetScopeDescription,
  type AssetScopeInputV1,
  type ManualColorLabel,
  type SimilarAsset,
  type SimilarityDimension,
  type SimilarityClusterResponse,
  type WorkflowAsset,
} from "../types";
import { filterContextDuplicateGroups } from "../assetContextMenu";
import { ArrowUpIcon, CheckIcon, CloseIcon, SearchIcon } from "./Icons";
import { RatingStars } from "./RatingStars";

export type WorkflowTool =
  "favorites" | "collections" | "search" | "duplicates" | "similar" | "compare" | "edit";

export type WorkflowSelectionModifiers = {
  ctrlKey?: boolean;
  metaKey?: boolean;
  shiftKey?: boolean;
};

interface WorkflowWorkspaceProps {
  libraryId: number;
  selectedAssetIds: number[];
  contextWorkflowAssetIds?: number[];
  activeAsset: AssetListItem | null;
  scope: AssetScopeInputV1;
  scopeDescription: AssetScopeDescription;
  onSelectAsset: (assetId: number) => void;
  onToggleSelection: (assetId: number, modifiers?: WorkflowSelectionModifiers) => void;
  onUpdateRating: (assetId: number, rating: number) => void | Promise<void>;
  onUpdateColorLabel: (
    assetId: number,
    colorLabel: ManualColorLabel | null,
  ) => void | Promise<void>;
  onOpenAsset: (assetId: number) => void | Promise<void>;
  onBack: () => void;
  onFavoriteChange: (assetId: number, favorite: boolean) => void;
  onCollectionSourceChange?: (collectionId: number) => void;
  onCollectionsChange?: () => void;
  initialTool?: WorkflowTool;
  embedded?: boolean;
  floatingSearch?: boolean;
}

const tabs: ReadonlyArray<{ id: WorkflowTool; label: string }> = [
  { id: "favorites", label: "收藏" },
  { id: "collections", label: "收藏夹" },
  { id: "search", label: "AI 搜索" },
  { id: "duplicates", label: "重复清理" },
  { id: "similar", label: "找相似" },
  { id: "compare", label: "比较" },
  { id: "edit", label: "图像编辑" },
];

export function WorkflowWorkspace({
  libraryId,
  selectedAssetIds,
  contextWorkflowAssetIds,
  activeAsset,
  scope,
  scopeDescription,
  onSelectAsset,
  onToggleSelection,
  onUpdateRating,
  onUpdateColorLabel,
  onOpenAsset,
  onBack,
  onFavoriteChange,
  onCollectionSourceChange,
  onCollectionsChange,
  initialTool = "search",
  embedded = false,
  floatingSearch = false,
}: WorkflowWorkspaceProps) {
  const [tab, setTab] = useState<WorkflowTool>(initialTool);
  const [favorites, setFavorites] = useState<WorkflowAsset[]>([]);
  const [collections, setCollections] = useState<CollectionSummary[]>([]);
  const [collection, setCollection] = useState<CollectionDetail | null>(null);
  const [duplicates, setDuplicates] = useState<DuplicateGroup[]>([]);
  const [searchResult, setSearchResult] = useState<LocalSearchResponse | null>(null);
  const [busy, setBusy] = useState(initialTool === "favorites" || initialTool === "collections");
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const duplicateReviewGroups = useMemo(
    () =>
      contextWorkflowAssetIds
        ? filterContextDuplicateGroups(duplicates, contextWorkflowAssetIds)
        : duplicates,
    [contextWorkflowAssetIds, duplicates],
  );
  const activeTab = tabs.find((item) => item.id === tab) ?? tabs[0];
  const isFloatingSearch = embedded && floatingSearch && tab === "search";

  useEffect(() => {
    if (tab !== "favorites" && tab !== "collections") return undefined;

    let cancelled = false;
    void Promise.all([fetchFavoriteAssets(libraryId), fetchCollections()])
      .then(([favoriteItems, collectionItems]) => {
        if (cancelled) return;
        setFavorites(favoriteItems);
        setCollections(collectionItems);
      })
      .catch((reason) => {
        if (!cancelled) setError(messageFrom(reason));
      })
      .finally(() => {
        if (!cancelled) setBusy(false);
      });
    return () => {
      cancelled = true;
    };
  }, [libraryId, tab]);

  useEffect(() => {
    if (tab !== "duplicates" || duplicates.length > 0) return;
    void fetchDuplicateGroups(libraryId)
      .then(setDuplicates)
      .catch((reason) => setError(messageFrom(reason)))
      .finally(() => setBusy(false));
  }, [duplicates.length, libraryId, tab]);

  const run = useCallback(async (operation: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    setMessage(null);
    try {
      await operation();
    } catch (reason) {
      setError(messageFrom(reason));
    } finally {
      setBusy(false);
    }
  }, []);

  const selectCollection = useCallback(
    (collectionId: number) =>
      run(async () => {
        setCollection(await fetchCollection(collectionId));
        if (!embedded) onCollectionSourceChange?.(collectionId);
      }),
    [embedded, onCollectionSourceChange, run],
  );

  const applySearchAssetMarkUpdate = useCallback(
    (assetId: number, update: Partial<Pick<WorkflowAsset, "rating" | "colorLabel">>) => {
      const targetIds = selectedAssetIds.includes(assetId) ? selectedAssetIds : [assetId];
      setSearchResult((current) => {
        if (!current) return current;
        return {
          ...current,
          items: current.items.map((item) =>
            targetIds.includes(item.id) ? { ...item, ...update } : item,
          ),
        };
      });
    },
    [selectedAssetIds],
  );

  const updateSearchAssetRating = useCallback(
    (assetId: number, rating: number) => {
      applySearchAssetMarkUpdate(assetId, { rating });
      void onUpdateRating(assetId, rating);
    },
    [applySearchAssetMarkUpdate, onUpdateRating],
  );

  const updateSearchAssetColorLabel = useCallback(
    (assetId: number, colorLabel: ManualColorLabel | null) => {
      applySearchAssetMarkUpdate(assetId, { colorLabel });
      void onUpdateColorLabel(assetId, colorLabel);
    },
    [applySearchAssetMarkUpdate, onUpdateColorLabel],
  );

  return (
    <section
      className={`workflow-workspace${embedded ? " workflow-workspace-embedded" : ""}${
        isFloatingSearch ? " workflow-workspace-floating-search" : ""
      }`}
      aria-label="查找与审阅"
    >
      {!embedded ? (
        <aside className="workflow-nav">
          <div className="workflow-nav-heading">
            <h2>查找与审阅</h2>
          </div>
          <div className="workflow-scope-summary">
            {tab === "similar" ? (
              <>
                <strong>当前图库</strong>
                <span>相似搜索范围</span>
              </>
            ) : (
              <>
                <strong>{scopeDescription.label}</strong>
                <span>
                  {scopeDescription.count.toLocaleString()} 张 ·
                  {scope.kind === "selection" ? "当前选择范围" : "当前查询范围"}
                </span>
                <small>{scope.kind === "selection" ? "显式选择范围" : "动态查询范围"}</small>
              </>
            )}
          </div>
          <nav aria-label="工作流工具">
            {tabs.map((item) => (
              <button
                type="button"
                key={item.id}
                className={tab === item.id ? "is-active" : ""}
                onClick={() => {
                  setBusy(item.id === "favorites" || item.id === "collections");
                  setTab(item.id);
                  setError(null);
                  setMessage(null);
                }}
              >
                <span>{item.label}</span>
              </button>
            ))}
          </nav>
          <button type="button" className="workflow-back-button" onClick={onBack}>
            返回图库
          </button>
        </aside>
      ) : null}

      <div className="workflow-content">
        {!isFloatingSearch ? (
          <header className="workflow-header">
            <div>
              {embedded && tab !== "similar" ? (
                <small>当前范围 · {scopeDescription.label}</small>
              ) : null}
              <h1>{activeTab.label}</h1>
              {embedded && tab !== "similar" ? (
                <span className="workflow-context-scope">
                  {scopeDescription.count.toLocaleString()} 张 ·
                  {scope.kind === "selection" ? "显式选择范围" : "当前查询范围"}
                </span>
              ) : null}
            </div>
            <div className="workflow-header-actions">
              <span className="workflow-safety-pill">本地 · 原图只读</span>
              {embedded ? (
                <button type="button" className="workflow-back-button" onClick={onBack}>
                  返回图库
                </button>
              ) : null}
            </div>
          </header>
        ) : null}
        {error ? <div className="workflow-banner is-error">{error}</div> : null}
        {message ? <div className="workflow-banner">{message}</div> : null}
        {busy ? <div className="workflow-progress">正在本机处理…</div> : null}

        {tab === "favorites" ? (
          <FavoritesView
            assets={favorites}
            onSelect={onSelectAsset}
            onRemove={(assetId) =>
              void run(async () => {
                await setAssetFavorite(assetId, false);
                setFavorites((items) => items.filter((asset) => asset.id !== assetId));
                onFavoriteChange(assetId, false);
                setMessage("已从收藏移除；星级与分类未改变。");
              })
            }
          />
        ) : null}

        {tab === "collections" ? (
          <CollectionsView
            collections={collections}
            collection={collection}
            selectedAssetIds={selectedAssetIds}
            onSelect={onSelectAsset}
            onSelectCollection={selectCollection}
            onCreate={(name) =>
              run(async () => {
                const created = await createCollection(name);
                setCollections(await fetchCollections());
                setCollection(await fetchCollection(created.id));
                if (!embedded) onCollectionSourceChange?.(created.id);
                onCollectionsChange?.();
                setMessage(`已创建收藏夹“${created.name}”。`);
              })
            }
            onDelete={(collectionId) =>
              run(async () => {
                await deleteCollection(collectionId);
                setCollection(null);
                setCollections(await fetchCollections());
                onCollectionsChange?.();
                setMessage("收藏夹已删除，原始图片未发生变化。");
              })
            }
            onAddSelected={(collectionId) =>
              run(async () => {
                await addAssetsToCollection(collectionId, selectedAssetIds);
                setCollection(await fetchCollection(collectionId));
                setCollections(await fetchCollections());
                onCollectionsChange?.();
                setMessage(`已加入 ${selectedAssetIds.length} 张图片。`);
              })
            }
            onRemoveAsset={(collectionId, assetId) =>
              run(async () => {
                await removeAssetsFromCollection(collectionId, [assetId]);
                setCollection(await fetchCollection(collectionId));
                setCollections(await fetchCollections());
                onCollectionsChange?.();
              })
            }
          />
        ) : null}

        {tab === "search" ? (
          <SearchView
            result={searchResult}
            onSelect={onSelectAsset}
            activeAssetId={activeAsset?.id ?? null}
            selectedAssetIds={selectedAssetIds}
            onToggleSelection={onToggleSelection}
            onUpdateRating={updateSearchAssetRating}
            onUpdateColorLabel={updateSearchAssetColorLabel}
            onOpenAsset={onOpenAsset}
            floating={isFloatingSearch}
            onDismiss={isFloatingSearch ? onBack : undefined}
            scopeSummary={
              isFloatingSearch
                ? `${scopeDescription.count.toLocaleString()} 张 · ${
                    scope.kind === "selection" ? "显式选择范围" : "当前查询范围"
                  }`
                : undefined
            }
            onSearch={(query) =>
              run(async () => {
                const result = await searchLocalImages(libraryId, query);
                setSearchResult(result);
                setMessage(`已在 ${result.embeddedAssetCount} 张已分析图片中完成本地检索。`);
              })
            }
          />
        ) : null}

        {tab === "duplicates" ? (
          <DuplicatesView
            groups={duplicateReviewGroups}
            onSelect={onSelectAsset}
            onRefresh={() =>
              run(async () => {
                setDuplicates(await fetchDuplicateGroups(libraryId));
              })
            }
            onCreateReview={() =>
              run(async () => {
                const reviewIds = duplicateReviewGroups.flatMap((group) =>
                  group.assets.slice(1).map((a) => a.id),
                );
                if (reviewIds.length === 0) return;
                const name = `重复待处理 ${new Date().toLocaleDateString("zh-CN")}`;
                const existing = (await fetchCollections()).find((item) => item.name === name);
                const target =
                  existing ??
                  (await createCollection(name, "精确重复文件的非保留项；仅供人工审阅。"));
                await addAssetsToCollection(target.id, reviewIds);
                setCollections(await fetchCollections());
                setMessage(
                  `已把 ${reviewIds.length} 张非保留项加入“${target.name}”；未删除或移动文件。`,
                );
              })
            }
          />
        ) : null}

        {tab === "similar" ? (
          <SimilarityView
            libraryId={libraryId}
            activeAsset={activeAsset}
            onSelect={onSelectAsset}
          />
        ) : null}

        {tab === "compare" ? (
          <CompareView
            assetIds={uniqueIds([
              ...selectedAssetIds,
              ...(activeAsset ? [activeAsset.id] : []),
            ]).slice(0, 4)}
          />
        ) : null}

        {tab === "edit" ? (
          <EditorView
            key={activeAsset?.id ?? "no-asset"}
            asset={activeAsset}
            onMessage={setMessage}
            onError={setError}
          />
        ) : null}
      </div>
    </section>
  );
}

function FavoritesView({
  assets,
  onSelect,
  onRemove,
}: {
  assets: WorkflowAsset[];
  onSelect: (assetId: number) => void;
  onRemove: (assetId: number) => void;
}) {
  return (
    <div className="workflow-section">
      <SectionIntro title="值得回看的图片" metric={`${assets.length} 张`} />
      {assets.length ? (
        <AssetMosaic
          assets={assets}
          onSelect={onSelect}
          actionLabel="移除收藏"
          onAction={onRemove}
        />
      ) : (
        <EmptyWorkflow title="还没有收藏" body="在图库卡片右上角点击心形按钮即可收藏。" />
      )}
    </div>
  );
}

function CollectionsView({
  collections,
  collection,
  selectedAssetIds,
  onSelect,
  onSelectCollection,
  onCreate,
  onDelete,
  onAddSelected,
  onRemoveAsset,
}: {
  collections: CollectionSummary[];
  collection: CollectionDetail | null;
  selectedAssetIds: number[];
  onSelect: (assetId: number) => void;
  onSelectCollection: (collectionId: number) => void;
  onCreate: (name: string) => Promise<void>;
  onDelete: (collectionId: number) => Promise<void>;
  onAddSelected: (collectionId: number) => Promise<void>;
  onRemoveAsset: (collectionId: number, assetId: number) => Promise<void>;
}) {
  const [name, setName] = useState("");
  return (
    <div className="workflow-section collection-layout">
      <div className="collection-rail">
        <form
          className="workflow-inline-form"
          onSubmit={(event) => {
            event.preventDefault();
            const nextName = name.trim();
            if (!nextName) return;
            setName("");
            void onCreate(nextName);
          }}
        >
          <input
            value={name}
            onChange={(event) => setName(event.target.value)}
            placeholder="新收藏夹名称"
            maxLength={100}
            aria-label="新收藏夹名称"
          />
          <button type="submit">新建</button>
        </form>
        <div className="collection-list">
          {collections.map((item) => (
            <button
              type="button"
              key={item.id}
              className={collection?.id === item.id ? "is-active" : ""}
              onClick={() => onSelectCollection(item.id)}
            >
              <span>{item.name}</span>
              <small>{item.assetCount}</small>
            </button>
          ))}
        </div>
      </div>
      <div className="collection-detail">
        {collection ? (
          <>
            <SectionIntro
              title={collection.name}
              body={collection.description || "收藏夹不会移动、复制或改名原始图片。"}
              metric={`${collection.assetCount} 张`}
            />
            <div className="workflow-actions">
              <button
                type="button"
                disabled={selectedAssetIds.length === 0}
                onClick={() => void onAddSelected(collection.id)}
              >
                加入已选 {selectedAssetIds.length} 张
              </button>
              <button
                type="button"
                className="is-danger"
                onClick={() => void onDelete(collection.id)}
              >
                删除收藏夹
              </button>
            </div>
            <AssetMosaic
              assets={collection.assets}
              onSelect={onSelect}
              actionLabel="移出收藏夹"
              onAction={(assetId) => void onRemoveAsset(collection.id, assetId)}
            />
          </>
        ) : (
          <EmptyWorkflow title="选择或新建收藏夹" body="先在图库选择图片，再将它们加入收藏夹。" />
        )}
      </div>
    </div>
  );
}

function SearchView({
  result,
  onSearch,
  onSelect,
  activeAssetId,
  selectedAssetIds,
  onToggleSelection,
  onUpdateRating,
  onUpdateColorLabel,
  onOpenAsset,
  floating = false,
  onDismiss,
  scopeSummary,
}: {
  result: LocalSearchResponse | null;
  onSearch: (query: string) => Promise<void>;
  onSelect: (assetId: number) => void;
  activeAssetId: number | null;
  selectedAssetIds: number[];
  onToggleSelection: (assetId: number, modifiers?: WorkflowSelectionModifiers) => void;
  onUpdateRating: (assetId: number, rating: number) => void | Promise<void>;
  onUpdateColorLabel: (
    assetId: number,
    colorLabel: ManualColorLabel | null,
  ) => void | Promise<void>;
  onOpenAsset: (assetId: number) => void | Promise<void>;
  floating?: boolean;
  onDismiss?: () => void;
  scopeSummary?: string;
}) {
  const [query, setQuery] = useState("");
  return (
    <div
      className={
        floating ? "workflow-section workflow-search-floating-section" : "workflow-section"
      }
    >
      {floating ? (
        <div className="ai-search-floating-heading">
          <div>
            <SearchIcon width="16" height="16" />
            <strong>AI 搜索</strong>
            <span>本地语义检索</span>
            {scopeSummary ? <small>{scopeSummary}</small> : null}
          </div>
          {onDismiss ? (
            <button
              type="button"
              className="ai-search-dismiss"
              aria-label="关闭 AI 搜索"
              onClick={onDismiss}
            >
              <CloseIcon width="14" height="14" />
            </button>
          ) : null}
        </div>
      ) : (
        <SectionIntro
          title="用自然语言找图"
          metric={result ? `${result.items.length} 个结果` : "本地"}
        />
      )}
      <form
        className={floating ? "ai-search-form ai-search-form-floating" : "ai-search-form"}
        onSubmit={(event) => {
          event.preventDefault();
          if (query.trim()) void onSearch(query.trim());
        }}
      >
        <textarea
          rows={2}
          value={query}
          autoFocus={floating}
          onChange={(event) => setQuery(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Escape" && onDismiss) {
              event.preventDefault();
              event.stopPropagation();
              onDismiss();
            } else if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
              event.preventDefault();
              event.currentTarget.form?.requestSubmit();
            }
          }}
          placeholder="描述你想找的画面，例如：夜晚的建筑、花、暖色人像"
          aria-label="本地 AI 搜索"
        />
        <div className="ai-search-composer-footer">
          <span className="ai-search-composer-note">本地语义检索 · 仅使用已完成分析的图片</span>
          <button
            type="submit"
            className="ai-search-submit"
            aria-label="本地搜索"
            title="本地搜索"
            disabled={!query.trim()}
          >
            <ArrowUpIcon width="15" height="15" />
            <span className="sr-only">搜索</span>
          </button>
        </div>
      </form>
      {result ? (
        <>
          <p className="workflow-meta">
            模型查询：{result.normalizedQuery} · 已分析 {result.embeddedAssetCount} 张
          </p>
          <AssetMosaic
            assets={result.items}
            onSelect={onSelect}
            activeAssetId={activeAssetId}
            selectedAssetIds={selectedAssetIds}
            onToggleSelection={onToggleSelection}
            onUpdateRating={onUpdateRating}
            onUpdateColorLabel={onUpdateColorLabel}
            onOpen={onOpenAsset}
            showSimilarity
          />
        </>
      ) : floating ? null : (
        <EmptyWorkflow
          title="输入画面描述"
          body="没有语义向量的图片不会参与搜索，可先在图库运行语义分析。"
        />
      )}
    </div>
  );
}

function DuplicatesView({
  groups,
  onSelect,
  onRefresh,
  onCreateReview,
}: {
  groups: DuplicateGroup[];
  onSelect: (assetId: number) => void;
  onRefresh: () => Promise<void>;
  onCreateReview: () => Promise<void>;
}) {
  const savings = groups.reduce((total, group) => total + group.reclaimableBytes, 0);
  return (
    <div className="workflow-section">
      <SectionIntro title="精确重复审阅" metric={`${groups.length} 组 · ${formatBytes(savings)}`} />
      <div className="workflow-actions">
        <button type="button" onClick={() => void onRefresh()}>
          重新检查
        </button>
        <button type="button" disabled={!groups.length} onClick={() => void onCreateReview()}>
          生成“重复待处理”收藏夹
        </button>
        <span>不会删除、移动或重命名任何原图。</span>
      </div>
      {groups.map((group, index) => (
        <article className="duplicate-group" key={group.fingerprint}>
          <header>
            <div>
              <strong>重复组 {index + 1}</strong>
              <small>{group.fingerprint.slice(0, 16)}…</small>
            </div>
            <span>
              {group.assets.length} 份 · 可审阅 {formatBytes(group.reclaimableBytes)}
            </span>
          </header>
          <AssetMosaic assets={group.assets} onSelect={onSelect} keeperFirst />
        </article>
      ))}
      {!groups.length ? (
        <EmptyWorkflow title="没有精确重复项" body="相似但不完全一致的图片请使用“相似聚类”。" />
      ) : null}
    </div>
  );
}

type SimilarityReference = Pick<WorkflowAsset, "id" | "fileName" | "fileSize" | "width" | "height">;

type SimilarityQueryState =
  | { key: string; status: "ready"; response: Awaited<ReturnType<typeof fetchSimilarAssetSearch>> }
  | { key: string; status: "error"; message: string };

function SimilarityView({
  libraryId,
  activeAsset,
  onSelect,
}: {
  libraryId: number;
  activeAsset: AssetListItem | null;
  onSelect: (assetId: number) => void;
}) {
  const [reference, setReference] = useState<SimilarityReference | null>(() =>
    activeAsset ? similarityReferenceFrom(activeAsset) : null,
  );
  const [dimension, setDimension] = useState<SimilarityDimension>("color");
  const [queryState, setQueryState] = useState<SimilarityQueryState | null>(null);
  const [focusedResult, setFocusedResult] = useState<SimilarAsset | null>(null);
  const [threshold, setThreshold] = useState(0.92);
  const [clusters, setClusters] = useState<SimilarityClusterResponse | null>(null);
  const [clusterBusy, setClusterBusy] = useState(false);
  const [clusterError, setClusterError] = useState<string | null>(null);
  const queryGeneration = useRef(0);
  const previousActiveAssetId = useRef<number | null>(activeAsset?.id ?? null);
  const queryKey = [libraryId, reference?.id ?? "none", dimension].join(":");
  const currentQuery = queryState?.key === queryKey ? queryState : null;
  const currentImage =
    focusedResult && activeAsset?.id === reference?.id
      ? focusedResult
      : (activeAsset ?? focusedResult);

  useEffect(() => {
    const nextActiveAssetId = activeAsset?.id ?? null;
    if (nextActiveAssetId !== null && nextActiveAssetId !== previousActiveAssetId.current) {
      setFocusedResult(null);
    }
    previousActiveAssetId.current = nextActiveAssetId;
  }, [activeAsset?.id]);

  useEffect(() => {
    if (!reference) {
      return undefined;
    }

    const generation = ++queryGeneration.current;
    let current = true;
    const key = [libraryId, reference.id, dimension].join(":");
    void fetchSimilarAssetSearch(libraryId, reference.id, dimension)
      .then((response) => {
        if (!current || generation !== queryGeneration.current) return;
        setQueryState({ key, status: "ready", response });
      })
      .catch((reason: unknown) => {
        if (!current || generation !== queryGeneration.current) return;
        setQueryState({ key, status: "error", message: messageFrom(reason) });
      });
    return () => {
      current = false;
      queryGeneration.current += 1;
    };
  }, [dimension, libraryId, reference]);

  async function runClustering() {
    setClusterBusy(true);
    setClusterError(null);
    try {
      setClusters(await fetchSimilarityClusters(libraryId, threshold));
    } catch (reason) {
      setClusterError(messageFrom(reason));
    } finally {
      setClusterBusy(false);
    }
  }

  const response = currentQuery?.status === "ready" ? currentQuery.response : null;
  const loading = Boolean(reference && currentQuery === null);
  const noComparableAssets =
    response !== null &&
    response.candidateCount > 0 &&
    response.candidateCount <= response.omittedCount;

  return (
    <div className="workflow-section similarity-section">
      <div className="similarity-query-controls">
        <div className="similarity-query-topline">
          <div className="similarity-reference">
            {reference ? (
              <>
                <div className="similarity-reference-thumb">
                  <WorkflowThumbnail
                    assetId={reference.id}
                    fileName={reference.fileName}
                    decorative
                  />
                </div>
                <div className="similarity-reference-name">
                  <small>参考照片</small>
                  <strong title={reference.fileName}>{reference.fileName}</strong>
                </div>
              </>
            ) : (
              <span className="similarity-no-reference">尚未选择参考照片</span>
            )}
          </div>
          <button
            type="button"
            className="secondary-action"
            disabled={!currentImage || currentImage.id === reference?.id}
            onClick={() => {
              if (!currentImage) return;
              setReference(similarityReferenceFrom(currentImage));
              setFocusedResult(null);
            }}
          >
            用当前图片作参考
          </button>
        </div>
        <div className="similarity-query-bottomline">
          <div className="similarity-dimensions" role="group" aria-label="相似度维度">
            {(
              [
                ["color", "颜色"],
                ["content", "内容"],
              ] as const
            ).map(([value, label]) => (
              <button
                type="button"
                key={value}
                className={dimension === value ? "is-active" : ""}
                aria-pressed={dimension === value}
                onClick={() => setDimension(value)}
              >
                {label}
              </button>
            ))}
          </div>
          <span className="similarity-library-scope">当前图库</span>
        </div>
      </div>

      {loading ? (
        <div className="workflow-progress" role="status">
          正在查找…
        </div>
      ) : null}
      {currentQuery?.status === "error" ? (
        <div className="workflow-banner is-error" role="alert">
          {currentQuery.message}
        </div>
      ) : null}
      {reference && !loading && currentQuery?.status === "ready" ? (
        <>
          {response?.items.length ? (
            <>
              <p className="similarity-result-summary">
                {dimension === "color" ? (
                  <>
                    按颜色接近程度排序 · 显示 {response.items.length.toLocaleString()} 张 ·
                    当前图库候选 {response.candidateCount.toLocaleString()} 张
                  </>
                ) : (
                  <>
                    {response.candidateCount.toLocaleString()} 张候选
                    {response.truncated ? " · 显示前 80 张" : ""}
                  </>
                )}
                {response.omittedCount > 0
                  ? " · 跳过 " + response.omittedCount + " 张缺少有效特征"
                  : ""}
              </p>
              <AssetMosaic
                assets={response.items}
                similarityFormat={dimension === "color" ? "color-score" : "score"}
                onSelect={(assetId) => {
                  const result = response.items.find((asset) => asset.id === assetId);
                  if (result) setFocusedResult(result);
                  onSelect(assetId);
                }}
                activeAssetId={currentImage?.id ?? reference.id}
                showSimilarity
              />
            </>
          ) : noComparableAssets ? (
            <EmptyWorkflow
              title={dimension === "color" ? "先完成颜色分析" : "先完成内容分析"}
              body={
                "当前图库中有 " +
                response.candidateCount +
                " 张候选，但没有可用的" +
                (dimension === "color" ? "颜色" : "内容") +
                "特征。"
              }
            />
          ) : response !== null && dimension === "color" && response.candidateCount > 0 ? (
            <EmptyWorkflow
              title="没有颜色足够接近的照片"
              body={
                "当前图库中有 " +
                (response.candidateCount - response.omittedCount) +
                " 张候选具备有效颜色特征，但没有照片通过严格颜色匹配。"
              }
            />
          ) : (
            <EmptyWorkflow title="没有相似图片" body="当前图库没有可比较的其他图片。" />
          )}
        </>
      ) : null}
      {!reference ? (
        <EmptyWorkflow title="聚焦一张照片开始查找" body="查找范围是当前图库。" />
      ) : null}

      <details className="similarity-cluster-tools">
        <summary>批量相似聚类</summary>
        <div className="similarity-cluster-controls">
          <label>
            阈值 {threshold.toFixed(2)}
            <input
              type="range"
              min="0.82"
              max="0.98"
              step="0.01"
              value={threshold}
              onChange={(event) => setThreshold(Number(event.target.value))}
            />
          </label>
          <button
            type="button"
            className="secondary-action"
            disabled={clusterBusy}
            onClick={() => void runClustering()}
          >
            {clusterBusy ? "正在聚类…" : "构建聚类"}
          </button>
        </div>
        {clusterError ? (
          <div className="workflow-banner is-error" role="alert">
            {clusterError}
          </div>
        ) : null}
        {clusters ? (
          <div className="cluster-list">
            <p className="workflow-meta">
              已分析 {clusters.embeddedAssetCount} 张 · 候选对 {clusters.candidatePairCount}
              {clusters.truncated ? " · 大图库已按 5000 张上限截断" : ""}
            </p>
            {clusters.clusters.map((cluster, index) => (
              <article className="duplicate-group" key={cluster.id}>
                <header>
                  <strong>相似组 {index + 1}</strong>
                  <span>{cluster.assets.length} 张</span>
                </header>
                <AssetMosaic assets={cluster.assets} onSelect={onSelect} showSimilarity />
              </article>
            ))}
          </div>
        ) : null}
      </details>
    </div>
  );
}

function similarityReferenceFrom(
  asset: AssetListItem | WorkflowAsset | SimilarAsset,
): SimilarityReference {
  return {
    id: asset.id,
    fileName: asset.fileName,
    fileSize: asset.fileSize,
    width: asset.width,
    height: asset.height,
  };
}

interface ComparePreviewState {
  assetId: number;
  attempt: number;
  status: "ready" | "error";
  source?: string;
}

function ComparePreviewSlot({ assetId, fit }: { assetId: number; fit: "contain" | "cover" }) {
  const [previewState, setPreviewState] = useState<ComparePreviewState | null>(null);
  const [attempt, setAttempt] = useState(0);
  const currentPreview =
    previewState?.assetId === assetId && previewState.attempt === attempt ? previewState : null;

  useEffect(() => {
    let cancelled = false;
    void fetchPreview(assetId, "screen", 1600, 1200)
      .then((source) => {
        if (cancelled) return;
        setPreviewState({ assetId, attempt, status: "ready", source });
      })
      .catch(() => {
        if (!cancelled) setPreviewState({ assetId, attempt, status: "error" });
      });
    return () => {
      cancelled = true;
    };
  }, [assetId, attempt]);

  return (
    <figure>
      {currentPreview?.status === "ready" && currentPreview.source ? (
        <img
          src={currentPreview.source}
          alt={`比较图片 ${assetId}`}
          style={{ objectFit: fit }}
          onError={() => setPreviewState({ assetId, attempt, status: "error" })}
        />
      ) : currentPreview?.status === "error" ? (
        <div className="compare-preview-error" role="alert">
          <span>这张图片的预览加载失败</span>
          <div className="workflow-actions">
            <button type="button" onClick={() => setAttempt((current) => current + 1)}>
              重试预览
            </button>
          </div>
        </div>
      ) : (
        <span role="status">加载预览…</span>
      )}
      <figcaption>#{assetId}</figcaption>
    </figure>
  );
}

function CompareView({ assetIds }: { assetIds: number[] }) {
  const [fit, setFit] = useState<"contain" | "cover">("contain");
  return (
    <div className="workflow-section compare-section">
      <SectionIntro title="双图 / 四图比较" metric={`${assetIds.length} / 4`} />
      <div className="workflow-actions">
        <button
          type="button"
          className={fit === "contain" ? "is-active" : ""}
          onClick={() => setFit("contain")}
        >
          适应画布
        </button>
        <button
          type="button"
          className={fit === "cover" ? "is-active" : ""}
          onClick={() => setFit("cover")}
        >
          填充画布
        </button>
      </div>
      {assetIds.length >= 2 ? (
        <div className={`compare-grid compare-count-${assetIds.length}`}>
          {assetIds.map((assetId) => (
            <ComparePreviewSlot key={assetId} assetId={assetId} fit={fit} />
          ))}
        </div>
      ) : (
        <EmptyWorkflow
          title="请先选择至少两张图片"
          body="返回图库，使用 Ctrl/⌘ 或 Shift 多选后再打开比较工具。"
        />
      )}
    </div>
  );
}

interface EditorPlanState {
  plan: EditExportPlan;
  assetId: number;
  recipe: EditRecipe;
  generation: number;
}

interface EditorPreviewState {
  assetId: number;
  recipe: EditRecipe;
  status: "loading" | "ready" | "error";
  source?: string;
  error?: string;
}

function cloneEditRecipe(recipe: EditRecipe): EditRecipe {
  return {
    ...recipe,
    crop: recipe.crop ? { ...recipe.crop } : null,
  };
}

function editRecipesEqual(left: EditRecipe, right: EditRecipe): boolean {
  const cropEqual =
    left.crop === null
      ? right.crop === null
      : right.crop !== null &&
        left.crop.x === right.crop.x &&
        left.crop.y === right.crop.y &&
        left.crop.width === right.crop.width &&
        left.crop.height === right.crop.height;

  return (
    cropEqual &&
    left.rotateDegrees === right.rotateDegrees &&
    left.flipHorizontal === right.flipHorizontal &&
    left.flipVertical === right.flipVertical &&
    left.exposure === right.exposure &&
    left.contrast === right.contrast &&
    left.saturation === right.saturation
  );
}

function editorPlanMatches(
  candidate: EditorPlanState,
  assetId: number,
  recipe: EditRecipe,
  generation: number,
): boolean {
  return (
    candidate.generation === generation &&
    candidate.assetId === assetId &&
    editRecipesEqual(candidate.recipe, recipe)
  );
}

function EditorView({
  asset,
  onMessage,
  onError,
}: {
  asset: AssetListItem | null;
  onMessage: (message: string | null) => void;
  onError: (message: string | null) => void;
}) {
  const [recipe, setRecipe] = useState<EditRecipe>(emptyEditRecipe);
  const [editPreview, setEditPreview] = useState<EditorPreviewState | null>(null);
  const [previewAttempt, setPreviewAttempt] = useState(0);
  const [planState, setPlanState] = useState<EditorPlanState | null>(null);
  const [completedExport, setCompletedExport] = useState<EditExportResult | null>(null);
  const [rollbackPlan, setRollbackPlan] = useState<EditRollbackPlan | null>(null);
  const [preparingPlanGeneration, setPreparingPlanGeneration] = useState<number | null>(null);
  const [currentPlanRequestGeneration, setCurrentPlanRequestGeneration] = useState(0);
  const [busy, setBusy] = useState(false);
  const requestVersion = useRef(0);
  const planRequestGeneration = useRef(0);
  const activePlanRequestGeneration = useRef<number | null>(null);
  const rollbackRequestGeneration = useRef(0);
  const busyRef = useRef(false);
  const mountedRef = useRef(true);
  const recipeRef = useRef(recipe);
  const assetIdRef = useRef(asset?.id ?? null);
  const completedExportRef = useRef(completedExport);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      planRequestGeneration.current += 1;
      rollbackRequestGeneration.current += 1;
    };
  }, []);

  useEffect(() => {
    if (!asset) return;
    const version = ++requestVersion.current;
    const requestedRecipe = cloneEditRecipe(recipe);
    const timer = window.setTimeout(() => {
      void renderEditPreview(asset.id, requestedRecipe)
        .then((url) => {
          if (requestVersion.current === version) {
            setEditPreview({
              assetId: asset.id,
              recipe: requestedRecipe,
              status: "ready",
              source: url,
            });
          }
        })
        .catch((reason) => {
          if (requestVersion.current === version) {
            setEditPreview({
              assetId: asset.id,
              recipe: requestedRecipe,
              status: "error",
              error: messageFrom(reason),
            });
          }
        });
    }, 180);
    return () => {
      window.clearTimeout(timer);
      if (requestVersion.current === version) requestVersion.current += 1;
    };
  }, [asset, previewAttempt, recipe]);

  const advancePlanRequestGeneration = () => {
    const generation = planRequestGeneration.current + 1;
    planRequestGeneration.current = generation;
    setCurrentPlanRequestGeneration(generation);
    return generation;
  };

  const invalidatePlan = () => {
    advancePlanRequestGeneration();
    activePlanRequestGeneration.current = null;
    setPlanState(null);
    setPreparingPlanGeneration(null);
  };

  const update = <K extends keyof EditRecipe>(key: K, value: EditRecipe[K]) => {
    invalidatePlan();
    const nextRecipe = { ...recipeRef.current, [key]: value };
    recipeRef.current = nextRecipe;
    setRecipe(nextRecipe);
  };

  const resetRecipe = () => {
    invalidatePlan();
    const nextRecipe = cloneEditRecipe(emptyEditRecipe);
    recipeRef.current = nextRecipe;
    setRecipe(nextRecipe);
  };

  const beginBusy = () => {
    if (busyRef.current) return false;
    busyRef.current = true;
    setBusy(true);
    return true;
  };

  const endBusy = () => {
    busyRef.current = false;
    if (mountedRef.current) setBusy(false);
  };

  const plan =
    planState &&
    asset &&
    editorPlanMatches(planState, asset.id, recipe, currentPlanRequestGeneration)
      ? planState.plan
      : null;

  const createPlan = () => {
    if (
      !asset ||
      busyRef.current ||
      activePlanRequestGeneration.current === planRequestGeneration.current
    ) {
      return;
    }

    const generation = advancePlanRequestGeneration();
    activePlanRequestGeneration.current = generation;
    const assetId = asset.id;
    const requestedRecipe = cloneEditRecipe(recipeRef.current);
    setPlanState(null);
    setPreparingPlanGeneration(generation);
    onError(null);

    const isCurrentRequest = () =>
      mountedRef.current &&
      planRequestGeneration.current === generation &&
      assetIdRef.current === assetId &&
      editRecipesEqual(recipeRef.current, requestedRecipe);

    void (async () => {
      try {
        const targetPath = await chooseEditedCopyTarget(asset.fileName);
        if (!targetPath || !isCurrentRequest()) return;

        const nextPlan = await previewEditExport(assetId, targetPath, requestedRecipe);
        if (!isCurrentRequest()) return;
        if (nextPlan.assetId !== assetId || !editRecipesEqual(nextPlan.recipe, requestedRecipe)) {
          onError("导出计划与当前图片或配方不匹配，请重新预览。");
          return;
        }

        setPlanState({
          plan: nextPlan,
          assetId,
          recipe: requestedRecipe,
          generation,
        });
      } catch (reason) {
        if (isCurrentRequest()) onError(messageFrom(reason));
      } finally {
        if (activePlanRequestGeneration.current === generation) {
          activePlanRequestGeneration.current = null;
        }
        if (mountedRef.current) {
          setPreparingPlanGeneration((current) => (current === generation ? null : current));
        }
      }
    })();
  };

  const confirmExport = () => {
    const planStateAtConfirmation = planState;
    if (
      !plan ||
      !asset ||
      !planStateAtConfirmation ||
      !editorPlanMatches(
        planStateAtConfirmation,
        asset.id,
        recipeRef.current,
        planRequestGeneration.current,
      ) ||
      planStateAtConfirmation.plan.planId !== plan.planId ||
      !beginBusy()
    ) {
      return;
    }

    const planToExecute = planStateAtConfirmation.plan;

    void executeEditExport(planToExecute.planId)
      .then((result) => {
        if (!mountedRef.current) return;
        invalidatePlan();
        rollbackRequestGeneration.current += 1;
        completedExportRef.current = result;
        setCompletedExport(result);
        setRollbackPlan(null);
        onMessage(`编辑副本已创建：${result.targetPath}`);
      })
      .catch((reason) => {
        if (mountedRef.current) onError(messageFrom(reason));
      })
      .finally(endBusy);
  };

  const previewRollback = () => {
    const exportToRollback = completedExportRef.current;
    if (!exportToRollback || !beginBusy()) return;

    const generation = ++rollbackRequestGeneration.current;
    void previewEditRollback(exportToRollback.planId)
      .then((nextPlan) => {
        if (
          mountedRef.current &&
          rollbackRequestGeneration.current === generation &&
          completedExportRef.current?.planId === exportToRollback.planId &&
          nextPlan.planId === exportToRollback.planId
        ) {
          setRollbackPlan(nextPlan);
        } else if (
          mountedRef.current &&
          rollbackRequestGeneration.current === generation &&
          completedExportRef.current?.planId === exportToRollback.planId
        ) {
          onError("回滚计划与当前生成副本不匹配，未执行回滚。");
        }
      })
      .catch((reason) => {
        if (
          mountedRef.current &&
          rollbackRequestGeneration.current === generation &&
          completedExportRef.current?.planId === exportToRollback.planId
        ) {
          onError(messageFrom(reason));
        }
      })
      .finally(endBusy);
  };

  const confirmRollback = () => {
    const exportToRollback = completedExportRef.current;
    if (
      !rollbackPlan ||
      !exportToRollback ||
      rollbackPlan.planId !== exportToRollback.planId ||
      !beginBusy()
    ) {
      return;
    }

    void executeEditRollback(rollbackPlan.planId)
      .then(() => {
        if (!mountedRef.current || completedExportRef.current?.planId !== exportToRollback.planId) {
          return;
        }
        rollbackRequestGeneration.current += 1;
        completedExportRef.current = null;
        setCompletedExport(null);
        setRollbackPlan(null);
        onMessage("编辑副本已回滚；原图未改变。");
      })
      .catch((reason) => {
        if (mountedRef.current) onError(messageFrom(reason));
      })
      .finally(endBusy);
  };

  const dismissCompletedExport = () => {
    if (busyRef.current) return;
    rollbackRequestGeneration.current += 1;
    completedExportRef.current = null;
    setCompletedExport(null);
    setRollbackPlan(null);
  };

  const squareCrop = useMemo(() => {
    if (!asset?.width || !asset.height) return null;
    if (asset.width > asset.height) {
      const width = asset.height / asset.width;
      return { x: (1 - width) / 2, y: 0, width, height: 1 };
    }
    const height = asset.width / asset.height;
    return { x: 0, y: (1 - height) / 2, width: 1, height };
  }, [asset]);

  const currentPreview =
    asset && editPreview?.assetId === asset.id && editRecipesEqual(editPreview.recipe, recipe)
      ? editPreview
      : null;

  if (!asset) {
    return (
      <EmptyWorkflow
        title="选择一张图片开始编辑"
        body="编辑配方只用于预览和另存副本，绝不写回原图。"
      />
    );
  }

  return (
    <div className="workflow-section editor-layout">
      <div className="editor-canvas">
        {currentPreview?.status === "ready" && currentPreview.source ? (
          <img
            src={currentPreview.source}
            alt={`${asset.fileName} 编辑预览`}
            onError={() =>
              setEditPreview({
                assetId: asset.id,
                recipe: cloneEditRecipe(recipe),
                status: "error",
                error: "编辑预览图像无法显示，请重试。",
              })
            }
          />
        ) : currentPreview?.status === "error" ? (
          <div className="workflow-banner is-error" role="alert">
            <span>{currentPreview.error || "预览生成失败。"}</span>
            <div className="workflow-actions">
              <button
                type="button"
                onClick={() => {
                  setEditPreview(null);
                  setPreviewAttempt((attempt) => attempt + 1);
                }}
              >
                重试预览
              </button>
            </div>
          </div>
        ) : (
          <span role="status">生成本地预览…</span>
        )}
        <div className="editor-canvas-meta">
          <strong>{asset.fileName}</strong>
          <span>源文件保持只读</span>
        </div>
      </div>
      <aside className="editor-controls">
        <SectionIntro
          title="非破坏性配方"
          body="旋转、翻转、裁剪与基础调色会在另存副本时应用。"
          metric="RECIPE"
        />
        <div className="editor-button-grid">
          <button
            type="button"
            onClick={() =>
              update(
                "rotateDegrees",
                ((recipe.rotateDegrees + 90) % 360) as EditRecipe["rotateDegrees"],
              )
            }
          >
            旋转 90°
          </button>
          <button
            type="button"
            className={recipe.flipHorizontal ? "is-active" : ""}
            onClick={() => update("flipHorizontal", !recipe.flipHorizontal)}
          >
            水平翻转
          </button>
          <button
            type="button"
            className={recipe.flipVertical ? "is-active" : ""}
            onClick={() => update("flipVertical", !recipe.flipVertical)}
          >
            垂直翻转
          </button>
          <button
            type="button"
            className={!recipe.crop ? "is-active" : ""}
            onClick={() => update("crop", null)}
          >
            原始比例
          </button>
          <button type="button" disabled={!squareCrop} onClick={() => update("crop", squareCrop)}>
            中心方形
          </button>
        </div>
        <Adjustment
          label="曝光"
          value={recipe.exposure}
          min={-2}
          max={2}
          step={0.1}
          onChange={(value) => update("exposure", value)}
        />
        <Adjustment
          label="对比度"
          value={recipe.contrast}
          min={-1}
          max={1}
          step={0.05}
          onChange={(value) => update("contrast", value)}
        />
        <Adjustment
          label="饱和度"
          value={recipe.saturation}
          min={-1}
          max={1}
          step={0.05}
          onChange={(value) => update("saturation", value)}
        />
        <div className="editor-export">
          <button
            type="button"
            disabled={busy || preparingPlanGeneration === currentPlanRequestGeneration}
            onClick={createPlan}
          >
            {preparingPlanGeneration === currentPlanRequestGeneration ? "准备中…" : "预览另存计划"}
          </button>
          <button type="button" onClick={resetRecipe}>
            重置配方
          </button>
        </div>
        {plan ? (
          <div className="export-confirmation">
            <strong>确认创建新文件</strong>
            <span title={plan.targetPath}>{plan.targetPath}</span>
            <small>目标已校验：不存在、位于图库根目录之外。执行前会再次校验源指纹。</small>
            <small id="edit-export-unavailable-note" role="status">
              编辑副本导出暂不可用；可继续预览和保存编辑方案。
            </small>
            <button
              type="button"
              disabled
              aria-describedby="edit-export-unavailable-note"
              title="编辑副本导出暂不可用"
              onClick={confirmExport}
            >
              确认另存副本
            </button>
          </div>
        ) : null}
        {completedExport ? (
          <div className="export-confirmation">
            <strong>副本已创建，可安全回滚</strong>
            <span title={completedExport.targetPath}>{completedExport.targetPath}</span>
            <small>回滚前会重新校验目标哈希；如果文件已被修改，将拒绝删除。</small>
            {rollbackPlan ? (
              <button type="button" disabled={busy} onClick={confirmRollback}>
                确认删除该生成副本
              </button>
            ) : (
              <button type="button" disabled={busy} onClick={previewRollback}>
                预览撤销
              </button>
            )}
            <small>关闭记录不会删除已生成的副本。</small>
            <button type="button" disabled={busy} onClick={dismissCompletedExport}>
              关闭记录
            </button>
          </div>
        ) : null}
      </aside>
    </div>
  );
}

function AssetMosaic({
  assets,
  onSelect,
  actionLabel,
  onAction,
  showSimilarity = false,
  similarityFormat = "percent",
  keeperFirst = false,
  activeAssetId = null,
  selectedAssetIds = [],
  onToggleSelection,
  onUpdateRating,
  onUpdateColorLabel,
  onOpen,
}: {
  assets: WorkflowAsset[] | SimilarAsset[];
  onSelect: (assetId: number) => void;
  actionLabel?: string;
  onAction?: (assetId: number) => void;
  showSimilarity?: boolean;
  similarityFormat?: "percent" | "score" | "color-score";
  keeperFirst?: boolean;
  activeAssetId?: number | null;
  selectedAssetIds?: number[];
  onToggleSelection?: (assetId: number, modifiers?: WorkflowSelectionModifiers) => void;
  onUpdateRating?: (assetId: number, rating: number) => void | Promise<void>;
  onUpdateColorLabel?: (
    assetId: number,
    colorLabel: ManualColorLabel | null,
  ) => void | Promise<void>;
  onOpen?: (assetId: number) => void | Promise<void>;
}) {
  return (
    <div className="workflow-mosaic">
      {assets.map((asset, index) => (
        <WorkflowAssetCard
          key={asset.id}
          asset={asset}
          active={activeAssetId === asset.id}
          selected={selectedAssetIds.includes(asset.id)}
          onSelect={onSelect}
          onToggleSelection={onToggleSelection}
          onUpdateRating={onUpdateRating}
          onUpdateColorLabel={onUpdateColorLabel}
          onOpen={onOpen}
          actionLabel={actionLabel}
          onAction={onAction}
          keeperFirst={keeperFirst && index === 0}
          showSimilarity={showSimilarity}
          similarityFormat={similarityFormat}
        />
      ))}
    </div>
  );
}

function WorkflowAssetCard({
  asset,
  active,
  selected,
  onSelect,
  onToggleSelection,
  onUpdateRating,
  onUpdateColorLabel,
  onOpen,
  actionLabel,
  onAction,
  keeperFirst,
  showSimilarity,
  similarityFormat,
}: {
  asset: WorkflowAsset | SimilarAsset;
  active: boolean;
  selected: boolean;
  onSelect: (assetId: number) => void;
  onToggleSelection?: (assetId: number, modifiers?: WorkflowSelectionModifiers) => void;
  onUpdateRating?: (assetId: number, rating: number) => void | Promise<void>;
  onUpdateColorLabel?: (
    assetId: number,
    colorLabel: ManualColorLabel | null,
  ) => void | Promise<void>;
  onOpen?: (assetId: number) => void | Promise<void>;
  actionLabel?: string;
  onAction?: (assetId: number) => void;
  keeperFirst: boolean;
  showSimilarity: boolean;
  similarityFormat: "percent" | "score" | "color-score";
}) {
  const markable = Boolean(onUpdateRating && onUpdateColorLabel);
  const shellClassName = [
    "workflow-asset",
    active ? "is-active" : "",
    selected ? "is-selected" : "",
    asset.rating > 0 ? "has-rating" : "",
    asset.colorLabel ? "has-color-label" : "",
  ]
    .filter(Boolean)
    .join(" ");
  const similarityValue =
    showSimilarity && "similarity" in asset
      ? similarityFormat !== "percent"
        ? asset.similarity.toFixed(2)
        : String(Math.round(asset.similarity * 100)) + "%"
      : "";
  const similarityLabel =
    showSimilarity && "similarity" in asset
      ? similarityFormat === "score"
        ? " 内容分 " + similarityValue
        : similarityFormat === "color-score"
          ? " 颜色分 " + similarityValue
          : " " + similarityValue
      : "";

  return (
    <article className={shellClassName} data-asset-id={asset.id}>
      {onToggleSelection ? (
        <button
          type="button"
          className={`workflow-asset-check${selected ? " is-selected" : ""}`}
          onClick={(event) => {
            event.stopPropagation();
            onToggleSelection(asset.id, {
              ctrlKey: event.ctrlKey,
              metaKey: event.metaKey,
              shiftKey: event.shiftKey,
            });
          }}
          aria-label={selected ? `取消选择 ${asset.fileName}` : `选择 ${asset.fileName}`}
          aria-pressed={selected}
        >
          {selected ? <CheckIcon width="13" height="13" /> : null}
        </button>
      ) : null}
      <button
        type="button"
        className="workflow-asset-preview"
        onClick={() => onSelect(asset.id)}
        onDoubleClick={(event) => {
          if (!onOpen) return;
          event.preventDefault();
          event.stopPropagation();
          void onOpen(asset.id);
        }}
        aria-current={active ? "true" : undefined}
        aria-pressed={active}
        aria-label={`${asset.fileName}${similarityLabel}${active ? "，当前图片" : ""}`}
        title={onOpen ? `${asset.fileName}（双击回到图库）` : asset.fileName}
      >
        <WorkflowThumbnail assetId={asset.id} fileName={asset.fileName} />
        {keeperFirst ? <span className="keeper-badge">建议保留</span> : null}
        {showSimilarity && "similarity" in asset ? (
          <span className="similarity-badge">
            {similarityFormat === "percent" ? similarityValue : similarityValue + " 分"}
          </span>
        ) : null}
      </button>
      <div className="workflow-asset-meta">
        <strong title={asset.fileName}>{asset.fileName}</strong>
        <span>
          {asset.width && asset.height
            ? `${asset.width} × ${asset.height}`
            : formatBytes(asset.fileSize)}
        </span>
      </div>
      {markable ? (
        <div
          className="workflow-asset-mark-controls"
          aria-label={`人工标记 ${asset.fileName}`}
          onPointerDown={(event) => event.stopPropagation()}
          onClick={(event) => event.stopPropagation()}
        >
          <RatingStars
            className="workflow-asset-rating-controls"
            value={asset.rating}
            ariaLabel="星级"
            buttonLabel={(rating) => `${rating} 星`}
            onChange={(rating) =>
              void onUpdateRating?.(asset.id, asset.rating === rating ? 0 : rating)
            }
          />
          <div className="workflow-asset-color-label-controls" role="group" aria-label="色标">
            {MANUAL_COLOR_LABEL_OPTIONS.map((option) => {
              const isActive = asset.colorLabel === option.id;
              return (
                <button
                  type="button"
                  key={option.id}
                  className={isActive ? "is-active" : ""}
                  style={{ backgroundColor: option.color }}
                  aria-label={option.label}
                  aria-pressed={isActive}
                  onClick={() => void onUpdateColorLabel?.(asset.id, isActive ? null : option.id)}
                />
              );
            })}
          </div>
        </div>
      ) : null}
      {actionLabel && onAction ? (
        <button type="button" className="workflow-asset-action" onClick={() => onAction(asset.id)}>
          {actionLabel}
        </button>
      ) : null}
    </article>
  );
}

function WorkflowThumbnail({
  assetId,
  fileName,
  decorative = false,
}: {
  assetId: number;
  fileName: string;
  decorative?: boolean;
}) {
  const [source, setSource] = useState<string | null>(null);
  useEffect(() => {
    let cancelled = false;
    void fetchThumbnail(assetId)
      .then((url) => {
        if (!cancelled) setSource(url);
      })
      .catch(() => {
        if (!cancelled) setSource(null);
      });
    return () => {
      cancelled = true;
    };
  }, [assetId]);
  return source ? (
    <img src={source} alt={decorative ? "" : fileName} aria-hidden={decorative} loading="lazy" />
  ) : (
    <span className="workflow-thumb-placeholder" aria-hidden={decorative}>
      IMG
    </span>
  );
}

function SectionIntro({ title, body, metric }: { title: string; body?: string; metric: string }) {
  return (
    <header className="workflow-section-intro">
      <div>
        <h2>{title}</h2>
        {body ? <p>{body}</p> : null}
      </div>
      <strong>{metric}</strong>
    </header>
  );
}

function EmptyWorkflow({ title, body }: { title: string; body: string }) {
  return (
    <div className="workflow-empty">
      <span>◎</span>
      <strong>{title}</strong>
      <p>{body}</p>
    </div>
  );
}

function Adjustment({
  label,
  value,
  min,
  max,
  step,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  onChange: (value: number) => void;
}) {
  return (
    <label className="editor-adjustment">
      <span>
        {label}
        <strong>
          {value > 0 ? "+" : ""}
          {value.toFixed(2)}
        </strong>
      </span>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(event) => onChange(Number(event.target.value))}
      />
    </label>
  );
}

function uniqueIds(ids: number[]): number[] {
  return [...new Set(ids)];
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 ** 2) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 ** 3) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
  return `${(bytes / 1024 ** 3).toFixed(1)} GB`;
}

function messageFrom(value: unknown): string {
  return value instanceof Error ? value.message : String(value);
}
