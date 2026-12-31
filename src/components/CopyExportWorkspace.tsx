import { useEffect, useRef, useState } from "react";

import {
  chooseOrganizationTargetFolder,
  createOrganizationPlanV2,
  grantOrganizationTargetParent,
  isDesktopRuntime,
  listRecentOrganizationPlansV2,
  readOrganizationPlanV2,
} from "../api";
import { formatBytes, formatDate } from "../format";
import {
  displayPath,
  parseUserFacingError,
  userErrorText,
  type UserFacingError,
} from "../userError";
import { DEFAULT_FILE_NAME_RULES } from "../copyExportNaming";
import { CopyExportJobPanel } from "./CopyExportJobPanel";
import { CopyExportNamingBuilder } from "./CopyExportNamingBuilder";
import type {
  AssetQuery,
  CopyExportConflictPolicy,
  CopyExportFileNameRules,
  CopyExportLayout,
  CopyExportRules,
  CopyPlanIssue,
  CopyTimeSource,
  CreateOrganizationPlanV2Request,
  MissingCaptureTimePolicy,
  OrganizationPlanV2,
  OrganizationPlanScopeV2,
  RecentOrganizationPlanV2,
  TargetParentGrantResponse,
} from "../types";
import "./organizationWorkspace.css";
import "./copyExportLayout.css";

const ITEM_PAGE_SIZE = 100;
const DEFAULT_PLAN_IPC_READY = isDesktopRuntime();
const DEFAULT_COPY_JOB_IPC_READY = isDesktopRuntime();

const defaultRules: CopyExportRules = {
  version: "copy-export-rules-v2",
  layout: "preserve_original",
  conflictPolicy: "block",
  missingCaptureTimePolicy: "filename_then_unknown_folder",
  markUnknownTimeInFlat: true,
  fileName: DEFAULT_FILE_NAME_RULES,
};

const LAYOUT_OPTIONS: { value: CopyExportLayout; label: string }[] = [
  { value: "preserve_original", label: "保留原目录和原文件名" },
  { value: "capture_year", label: "按拍摄年份整理" },
  { value: "capture_year_month", label: "按拍摄年月整理" },
  { value: "capture_year_month_day", label: "按拍摄年月日整理" },
  { value: "flat", label: "全部平铺在一个文件夹" },
  { value: "library_folder", label: "按图库分目录（目录内保留原结构）" },
];

const MISSING_TIME_OPTIONS: { value: MissingCaptureTimePolicy; label: string }[] = [
  { value: "filename_then_unknown_folder", label: "用文件名里的时间，没有就放入“未知日期”" },
  { value: "filename_then_preserve_original_folders", label: "用文件名里的时间，没有就保留原目录" },
  { value: "unknown_folder", label: "一律放入“未知日期”" },
  { value: "preserve_original_folders", label: "一律保留原目录" },
  { value: "modified_time", label: "用文件修改时间（通常等于复制当天，慎用）" },
  { value: "skip", label: "跳过这些文件" },
  { value: "block", label: "阻止整份预览（不推荐）" },
];

const TIME_SOURCE_LABELS: Record<CopyTimeSource, string> = {
  exif: "拍摄时间",
  filename: "文件名时间（推测）",
  modified: "修改时间（推测）",
  unknown: "时间未知",
};

interface CopyExportWorkspaceProps {
  query: AssetQuery;
  selectedAssetIds: number[];
  hasSelection?: boolean;
  selectionReady?: boolean;
  matchedCount: number;
  onClose: () => void;
  planIpcReady?: boolean;
  copyJobIpcReady?: boolean;
}

type RequestState = "idle" | "choosing" | "granting" | "creating" | "reading";

export function CopyExportWorkspace({
  query,
  selectedAssetIds,
  hasSelection = selectedAssetIds.length > 0,
  selectionReady = true,
  matchedCount,
  onClose,
  planIpcReady = DEFAULT_PLAN_IPC_READY,
  copyJobIpcReady = DEFAULT_COPY_JOB_IPC_READY,
}: CopyExportWorkspaceProps) {
  const [scopeKind, setScopeKind] = useState<"query" | "explicit_assets">(
    hasSelection ? "explicit_assets" : "query",
  );
  const [layout, setLayout] = useState<CopyExportLayout>("preserve_original");
  const [conflictPolicy, setConflictPolicy] = useState<CopyExportConflictPolicy>("block");
  const [missingCaptureTimePolicy, setMissingCaptureTimePolicy] =
    useState<MissingCaptureTimePolicy>("filename_then_unknown_folder");
  const [markUnknownTimeInFlat, setMarkUnknownTimeInFlat] = useState(true);
  const [fileNameRules, setFileNameRules] =
    useState<CopyExportFileNameRules>(DEFAULT_FILE_NAME_RULES);
  const [parentPath, setParentPath] = useState("");
  const [parentGrant, setParentGrant] = useState<TargetParentGrantResponse | null>(null);
  const [childName, setChildName] = useState("整理结果");
  const [requestState, setRequestState] = useState<RequestState>("idle");
  const [plan, setPlan] = useState<OrganizationPlanV2 | null>(null);
  const [planQueryKey, setPlanQueryKey] = useState<string | null>(null);
  const [requestQueryKey, setRequestQueryKey] = useState<string | null>(null);
  const [recentPlans, setRecentPlans] = useState<RecentOrganizationPlanV2[]>([]);
  const [selectedRecentPlanId, setSelectedRecentPlanId] = useState("");
  const [error, setError] = useState<UserFacingError | null>(null);
  const [parentError, setParentError] = useState<UserFacingError | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [previewGeneration, setPreviewGeneration] = useState(0);
  const [copyExportActionContainer, setCopyExportActionContainer] = useState<HTMLDivElement | null>(
    null,
  );
  const mountedRef = useRef(true);
  const requestGenerationRef = useRef(0);
  const planIpcReadyRef = useRef(planIpcReady);
  const queryKey = JSON.stringify(query);
  const previousQueryKeyRef = useRef(queryKey);
  planIpcReadyRef.current = planIpcReady;

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      requestGenerationRef.current += 1;
    };
  }, []);

  useEffect(() => {
    if (!planIpcReady) return undefined;
    let active = true;
    void listRecentOrganizationPlansV2()
      .then((items) => {
        if (active) setRecentPlans(items);
      })
      .catch((reason: unknown) => {
        if (active) setNotice(`无法读取已保存的预览：${userErrorText(reason)}`);
      });
    return () => {
      active = false;
    };
  }, [planIpcReady]);

  useEffect(() => {
    if (
      !import.meta.env.DEV ||
      new URLSearchParams(window.location.search).get("visual-fixture") !== "organization"
    ) {
      return undefined;
    }

    let active = true;
    void import("../test/visual-fixture").then(({ visualCopyExportPlanFixture }) => {
      if (!active) return;
      const fixture = visualCopyExportPlanFixture();
      setPlan(fixture);
      setPlanQueryKey(queryKey);
      setSelectedRecentPlanId(fixture.summary.planId);
      setRecentPlans([
        {
          planId: fixture.summary.planId,
          revision: fixture.summary.revision,
          status: fixture.summary.status,
          targetRoot: fixture.summary.targetRoot,
          matchedCount: fixture.summary.matchedCount,
          eligibleCount: fixture.summary.eligibleCount,
          blockedCount: fixture.summary.blockedCount,
          createdAt: fixture.summary.createdAt,
        },
      ]);
    });
    return () => {
      active = false;
    };
  }, [queryKey]);

  useEffect(() => {
    if (previousQueryKeyRef.current === queryKey) return;
    previousQueryKeyRef.current = queryKey;
    if (scopeKind !== "query") return;
    requestGenerationRef.current += 1;
  }, [queryKey, scopeKind]);

  const scope: OrganizationPlanScopeV2 =
    scopeKind === "explicit_assets"
      ? { kind: "explicit_assets", assetIds: [...new Set(selectedAssetIds)] }
      : { kind: "query", query };
  const staleQueryPlan = plan !== null && planQueryKey !== null && planQueryKey !== queryKey;
  const visiblePlan = staleQueryPlan ? null : plan;
  const currentRequestState =
    scopeKind === "query" &&
    requestQueryKey !== null &&
    requestQueryKey !== queryKey &&
    (requestState === "creating" || requestState === "reading")
      ? "idle"
      : requestState;
  const staleQueryRequest =
    scopeKind === "query" &&
    requestQueryKey !== null &&
    requestQueryKey !== queryKey &&
    (requestState === "creating" || requestState === "reading");
  const effectiveNotice =
    staleQueryPlan || staleQueryRequest ? "当前筛选已变化；旧预览已清除，请重新生成。" : notice;
  const footerTargetPath =
    visiblePlan?.summary.targetRoot ?? targetPathPreview(parentPath, childName);
  const builderDisabled = currentRequestState !== "idle";
  const displayedScope = visiblePlan?.summary.scope ?? scope;
  const displayedMatchedCount = visiblePlan?.summary.matchedCount ?? matchedCount;
  const displayedSelectedCount =
    displayedScope.kind === "explicit_assets"
      ? displayedScope.assetIds.length
      : selectedAssetIds.length;
  const canCreatePlan =
    planIpcReady &&
    selectionReady &&
    parentGrant !== null &&
    childName.trim().length > 0 &&
    (scopeKind === "query" || selectedAssetIds.length > 0) &&
    currentRequestState === "idle";
  const pageCount = visiblePlan
    ? Math.max(1, Math.ceil(visiblePlan.itemTotal / visiblePlan.itemPageSize))
    : 0;

  async function selectParentDirectory() {
    setError(null);
    setNotice(null);
    setParentError(null);
    setRequestState("choosing");
    try {
      const selectedPath = await chooseOrganizationTargetFolder();
      if (!mountedRef.current || !selectedPath) return;
      invalidateCurrentPlan();
      setParentPath(selectedPath);
      setParentGrant(null);
      if (!planIpcReadyRef.current) {
        setNotice("整理预览仅在 PhotoOrganizer 桌面应用中可用；浏览器预览不会创建计划。");
        return;
      }
      setRequestState("granting");
      const grant = await grantOrganizationTargetParent(selectedPath);
      if (mountedRef.current) {
        setParentGrant(grant);
        setParentPath(grant.displayPath);
      }
    } catch (reason) {
      if (mountedRef.current) {
        setParentPath("");
        setParentGrant(null);
        setParentError(parseUserFacingError(reason));
      }
    } finally {
      if (mountedRef.current) setRequestState("idle");
    }
  }

  function invalidateCurrentPlan() {
    const hadPreview = plan !== null || requestState === "creating" || requestState === "reading";
    requestGenerationRef.current += 1;
    setPreviewGeneration((generation) => generation + 1);
    setPlan(null);
    setPlanQueryKey(null);
    setSelectedRecentPlanId("");
    if (requestState === "creating" || requestState === "reading") setRequestState("idle");
    if (hadPreview) setNotice("设置已更改；旧预览已清除，请重新生成。");
  }

  function updateBuilderValue<T>(setter: (value: T) => void, value: T) {
    invalidateCurrentPlan();
    setter(value);
  }

  function changeLayout(next: CopyExportLayout) {
    invalidateCurrentPlan();
    setLayout(next);
    // A flat folder collects every file in one place, so identical names are
    // likely; blocking the whole preview would be the wrong default there.
    if (next === "flat" && conflictPolicy === "block") {
      setConflictPolicy("sequence");
      setNotice("平铺会把所有文件放在同一层，同名概率更高；已把“同名文件”改为追加序号。");
    }
  }

  async function generatePlan() {
    if (!canCreatePlan || !parentGrant) return;
    const generation = ++requestGenerationRef.current;
    setPreviewGeneration((value) => value + 1);
    setPlanQueryKey(scope.kind === "query" ? queryKey : null);
    setRequestQueryKey(queryKey);
    setRequestState("creating");
    setError(null);
    setNotice(null);
    setPlan(null);
    const request: CreateOrganizationPlanV2Request = {
      scope,
      target: { parentGrantId: parentGrant.grantId, childName: childName.trim() },
      rules: {
        ...defaultRules,
        layout,
        conflictPolicy,
        missingCaptureTimePolicy,
        markUnknownTimeInFlat,
        fileName: fileNameRules,
      },
    };
    try {
      const summary = await createOrganizationPlanV2(request);
      if (!mountedRef.current || generation !== requestGenerationRef.current) return;
      setRequestState("reading");
      const snapshot = await readOrganizationPlanV2(summary.planId, 1, ITEM_PAGE_SIZE);
      if (!mountedRef.current || generation !== requestGenerationRef.current) return;
      setPlan(snapshot);
      setSelectedRecentPlanId(summary.planId);
      const recent = await listRecentOrganizationPlansV2();
      if (mountedRef.current && generation === requestGenerationRef.current) setRecentPlans(recent);
    } catch (reason) {
      if (mountedRef.current && generation === requestGenerationRef.current) {
        setError(parseUserFacingError(reason));
      }
    } finally {
      if (mountedRef.current && generation === requestGenerationRef.current) {
        setRequestState("idle");
      }
    }
  }

  async function restorePlan(planId: string) {
    if (!planIpcReady || !planId) return;
    const generation = ++requestGenerationRef.current;
    setPreviewGeneration((value) => value + 1);
    setPlanQueryKey(null);
    setRequestQueryKey(queryKey);
    setParentGrant(null);
    setParentPath("");
    setSelectedRecentPlanId(planId);
    setRequestState("reading");
    setError(null);
    try {
      const snapshot = await readOrganizationPlanV2(planId, 1, ITEM_PAGE_SIZE);
      if (!mountedRef.current || generation !== requestGenerationRef.current) return;
      setPlan(snapshot);
      setPlanQueryKey(null);
      setScopeKind(snapshot.summary.scope.kind);
      setLayout(snapshot.summary.rules.layout);
      setConflictPolicy(snapshot.summary.rules.conflictPolicy);
      setMissingCaptureTimePolicy(snapshot.summary.rules.missingCaptureTimePolicy);
      setMarkUnknownTimeInFlat(snapshot.summary.rules.markUnknownTimeInFlat ?? true);
      setFileNameRules(snapshot.summary.rules.fileName ?? DEFAULT_FILE_NAME_RULES);
    } catch (reason) {
      if (mountedRef.current && generation === requestGenerationRef.current) {
        setError(parseUserFacingError(reason));
      }
    } finally {
      if (mountedRef.current && generation === requestGenerationRef.current) {
        setRequestState("idle");
      }
    }
  }

  async function readPlanPage(page: number) {
    if (!visiblePlan || page < 1 || page > pageCount || page === visiblePlan.itemPage) return;
    const generation = ++requestGenerationRef.current;
    setRequestQueryKey(queryKey);
    setRequestState("reading");
    setError(null);
    try {
      const snapshot = await readOrganizationPlanV2(
        visiblePlan.summary.planId,
        page,
        ITEM_PAGE_SIZE,
      );
      if (!mountedRef.current || generation !== requestGenerationRef.current) return;
      setPlan(snapshot);
    } catch (reason) {
      if (mountedRef.current && generation === requestGenerationRef.current) {
        setError(parseUserFacingError(reason));
      }
    } finally {
      if (mountedRef.current && generation === requestGenerationRef.current) {
        setRequestState("idle");
      }
    }
  }

  return (
    <section
      className="organization-workspace copy-export-workspace"
      aria-label="安全复制预览工作区"
    >
      <div className="organization-safety-banner">
        <div className="copy-export-title-group">
          <h1>导出预览</h1>
          <span className="organization-scope-chip">
            {displayedScope.kind === "query"
              ? `全部匹配 ${displayedMatchedCount.toLocaleString()} 张`
              : `已选择 ${displayedSelectedCount.toLocaleString()} 张`}
          </span>
        </div>
      </div>
      <div className="copy-export-content">
        {error ? <UserErrorBlock error={error} /> : null}
        {effectiveNotice ? (
          <div className="organization-message" role="status">
            {effectiveNotice}
          </div>
        ) : null}

        <div className="organization-columns copy-export-columns">
          <aside className="organization-controls copy-export-controls" aria-label="复制范围与规则">
            <div className="organization-panel-heading copy-export-panel-heading">
              <h2>复制设置</h2>
              <span>目标与命名</span>
            </div>
            <div className="copy-export-settings-scroll">
              <fieldset className="organization-fieldset" disabled={builderDisabled}>
                <legend>图片范围</legend>
                <label>
                  <input
                    type="radio"
                    name="copy-scope"
                    checked={scopeKind === "query"}
                    onChange={() => updateBuilderValue(setScopeKind, "query")}
                  />
                  当前全部匹配 <span>{displayedMatchedCount.toLocaleString()}</span>
                </label>
                <label>
                  <input
                    type="radio"
                    name="copy-scope"
                    checked={scopeKind === "explicit_assets"}
                    disabled={
                      selectedAssetIds.length === 0 && displayedScope.kind !== "explicit_assets"
                    }
                    onChange={() => updateBuilderValue(setScopeKind, "explicit_assets")}
                  />
                  只复制已选图片 <span>{displayedSelectedCount.toLocaleString()}</span>
                </label>
              </fieldset>

              <div className="organization-control-group">
                <label htmlFor="copy-target-parent">新目录放在</label>
                <div className="organization-target-input">
                  <input
                    id="copy-target-parent"
                    value={parentPath}
                    readOnly
                    title={parentPath || undefined}
                    placeholder="选择一个现有父目录"
                  />
                  <button
                    type="button"
                    className="tool-button"
                    disabled={currentRequestState !== "idle"}
                    onClick={() => void selectParentDirectory()}
                  >
                    {currentRequestState === "choosing"
                      ? "打开中…"
                      : currentRequestState === "granting"
                        ? "验证中…"
                        : "选择"}
                  </button>
                </div>
                {parentError ? <UserErrorBlock error={parentError} compact /> : null}
              </div>

              <div className="organization-control-group">
                <label htmlFor="copy-target-child">新目录名称</label>
                <input
                  id="copy-target-child"
                  className="template-input"
                  value={childName}
                  disabled={builderDisabled}
                  onChange={(event) => updateBuilderValue(setChildName, event.target.value)}
                  placeholder="例如：周末旅行"
                />
              </div>

              <div className="organization-control-group">
                <label htmlFor="copy-layout">目录布局</label>
                <select
                  id="copy-layout"
                  value={layout}
                  disabled={builderDisabled}
                  onChange={(event) => changeLayout(event.target.value as CopyExportLayout)}
                >
                  {LAYOUT_OPTIONS.map((option) => (
                    <option value={option.value} key={option.value}>
                      {option.label}
                    </option>
                  ))}
                </select>
              </div>

              {layout === "flat" ? (
                <div className="organization-control-group">
                  <label className="copy-export-checkbox">
                    <input
                      type="checkbox"
                      checked={markUnknownTimeInFlat}
                      disabled={builderDisabled}
                      onChange={(event) =>
                        updateBuilderValue(setMarkUnknownTimeInFlat, event.target.checked)
                      }
                    />
                    给时间未知的文件加“未知时间_”前缀
                  </label>
                  <p className="organization-space-note">
                    平铺没有“未知日期”文件夹，所以改用文件名前缀标注。
                  </p>
                </div>
              ) : null}

              <details className="organization-advanced-options" open>
                <summary>文件重命名</summary>
                <CopyExportNamingBuilder
                  disabled={builderDisabled}
                  rules={fileNameRules}
                  onChange={(next) => updateBuilderValue(setFileNameRules, next)}
                  previewRules={{
                    ...defaultRules,
                    layout,
                    conflictPolicy,
                    missingCaptureTimePolicy,
                    markUnknownTimeInFlat,
                    fileName: fileNameRules,
                  }}
                  scope={scope}
                  ipcReady={planIpcReady}
                />
              </details>

              <details className="organization-advanced-options">
                <summary>高级规则</summary>
                <div className="organization-rule-row">
                  <label>
                    同名文件
                    <select
                      value={conflictPolicy}
                      disabled={builderDisabled}
                      onChange={(event) =>
                        updateBuilderValue(
                          setConflictPolicy,
                          event.target.value as CopyExportConflictPolicy,
                        )
                      }
                    >
                      <option value="block">阻止并提示</option>
                      <option value="skip">跳过并列出</option>
                      <option value="sequence">追加序号</option>
                      <option value="short_hash">追加短标识</option>
                    </select>
                  </label>
                  <label>
                    缺少拍摄时间
                    <select
                      value={missingCaptureTimePolicy}
                      disabled={builderDisabled}
                      onChange={(event) =>
                        updateBuilderValue(
                          setMissingCaptureTimePolicy,
                          event.target.value as MissingCaptureTimePolicy,
                        )
                      }
                    >
                      {MISSING_TIME_OPTIONS.map((option) => (
                        <option value={option.value} key={option.value}>
                          {option.label}
                        </option>
                      ))}
                    </select>
                  </label>
                  <p className="organization-space-note">
                    只在按日期整理或按日期重命名时生效；文件名时间来自微信、相机等导出命名，属于推测值，不会写回图库。
                  </p>
                </div>
              </details>

              {!planIpcReady ? (
                <p className="organization-space-note" role="status">
                  整理预览仅在 PhotoOrganizer 桌面应用中可用。
                </p>
              ) : null}
            </div>
          </aside>

          <section
            className="organization-preview copy-export-preview-panel"
            aria-label="复制目标预览"
          >
            <div className="organization-preview-heading copy-export-preview-heading copy-export-panel-heading">
              <div>
                <h2>文件清单</h2>
              </div>
              <details className="copy-export-history-disclosure">
                <summary>恢复已保存的预览</summary>
                <label className="sr-only" htmlFor="recent-copy-plan">
                  恢复已保存的预览
                </label>
                <select
                  id="recent-copy-plan"
                  value={staleQueryPlan ? "" : selectedRecentPlanId}
                  disabled={!planIpcReady || currentRequestState !== "idle"}
                  onChange={(event) => void restorePlan(event.target.value)}
                  aria-label="恢复已保存的预览"
                  className="copy-export-select"
                >
                  <option value="">选择预览记录</option>
                  {recentPlans.map((recent) => (
                    <option value={recent.planId} key={recent.planId} title={recent.targetRoot}>
                      {formatDate(recent.createdAt)} · {targetFolderName(recent.targetRoot)} ·{" "}
                      {recent.matchedCount} 张
                    </option>
                  ))}
                </select>
              </details>
            </div>

            <div className="copy-export-preview-body">
              <CopyExportJobPanel
                plan={visiblePlan?.summary ?? null}
                planGeneration={previewGeneration}
                jobIpcReady={copyJobIpcReady}
                actionContainer={copyExportActionContainer}
              />

              <div className="copy-export-list-region">
                {visiblePlan ? (
                  <>
                    <div className="organization-mapping-heading">
                      <span>
                        第 {visiblePlan.itemPage} / {pageCount || 1} 页 · 共{" "}
                        {visiblePlan.itemTotal.toLocaleString()} 项
                      </span>
                      <span className="copy-export-time-stats">
                        {timeStatsText(visiblePlan.summary)}
                      </span>
                    </div>
                    <div
                      className="organization-mapping-table copy-export-file-list"
                      role="table"
                      aria-label="复制文件清单"
                    >
                      <div className="organization-mapping-row is-header" role="row">
                        <span role="columnheader">文件名</span>
                        <span role="columnheader">预期保存路径</span>
                        <span role="columnheader">大小</span>
                      </div>
                      {visiblePlan.items.map((item) => (
                        <div
                          className="organization-mapping-row copy-export-file-row"
                          key={`${item.ordinal}:${item.assetId}`}
                          role="row"
                        >
                          <span
                            role="cell"
                            className="copy-export-file-name"
                            title={item.sourcePath}
                          >
                            {item.targetFileName &&
                            item.targetFileName !== relativeFileName(item.sourceRelativePath) ? (
                              <>
                                <span className="copy-export-new-name">{item.targetFileName}</span>
                                <small className="copy-export-old-name">
                                  原：{relativeFileName(item.sourceRelativePath)}
                                </small>
                              </>
                            ) : (
                              relativeFileName(item.sourceRelativePath)
                            )}
                            {item.timeSource === "exif" ? null : (
                              <small className={`copy-export-time-badge is-${item.timeSource}`}>
                                {TIME_SOURCE_LABELS[item.timeSource]}
                              </small>
                            )}
                          </span>
                          <span
                            role="cell"
                            className="copy-export-target-cell"
                            title={item.targetRelativePath || item.targetPath}
                          >
                            <span className="copy-export-target-relative-path">
                              {item.targetRelativePath || "暂时无法生成保存位置"}
                            </span>
                            {copyItemReason(item) ? (
                              <small className="copy-export-item-reason">
                                {copyItemReason(item)}
                              </small>
                            ) : null}
                          </span>
                          <span role="cell" className="copy-export-file-size">
                            {formatBytes(item.sourceSize)}
                          </span>
                        </div>
                      ))}
                      {visiblePlan.items.length === 0 ? (
                        <div className="organization-empty copy-export-empty-state is-compact">
                          <strong>此预览没有可列出的文件</strong>
                        </div>
                      ) : null}
                    </div>
                    {unlistedPlanIssues(visiblePlan).length > 0 ? (
                      <ul className="copy-export-plan-issues" aria-label="其他预览问题">
                        {unlistedPlanIssues(visiblePlan).map((issue, index) => (
                          <li key={`${issue.code}:${index}`}>{copyIssueMessage(issue)}</li>
                        ))}
                      </ul>
                    ) : null}
                    <div className="organization-actions" aria-label="预览分页">
                      <button
                        type="button"
                        className="tool-button"
                        disabled={currentRequestState !== "idle" || visiblePlan.itemPage <= 1}
                        onClick={() => void readPlanPage(visiblePlan.itemPage - 1)}
                      >
                        上一页
                      </button>
                      <button
                        type="button"
                        className="tool-button"
                        disabled={
                          currentRequestState !== "idle" || visiblePlan.itemPage >= pageCount
                        }
                        onClick={() => void readPlanPage(visiblePlan.itemPage + 1)}
                      >
                        下一页
                      </button>
                    </div>
                  </>
                ) : (
                  <div className="organization-empty copy-export-empty-state">
                    <strong>设置范围和去向后生成预览</strong>
                  </div>
                )}
              </div>
            </div>
          </section>
        </div>
      </div>
      <footer className="copy-export-footer" aria-label="导出预览摘要与操作">
        <div
          className={`copy-export-footer-status${visiblePlan?.summary.blockedCount ? " is-blocked" : ""}`}
          role="status"
        >
          <span className="copy-export-footer-indicator" aria-hidden="true" />
          <div className="copy-export-footer-status-copy">
            <strong>
              {visiblePlan
                ? `${visiblePlan.summary.eligibleCount.toLocaleString()} 项可复制`
                : "尚未生成预览"}
            </strong>
            <span>
              {visiblePlan
                ? `${visiblePlan.summary.blockedCount.toLocaleString()} 项阻止 · ${visiblePlan.summary.skippedCount.toLocaleString()} 项跳过 · 预计 ${formatBytes(visiblePlan.summary.estimatedBytes)}`
                : "设置范围与目标文件夹后，生成安全预览。"}
            </span>
          </div>
        </div>
        <div className="copy-export-footer-destination" title={footerTargetPath || undefined}>
          {footerTargetPath ? displayPath(footerTargetPath) : "尚未选择目标文件夹"}
        </div>
        <div className="organization-actions copy-export-footer-actions">
          <button type="button" className="tool-button" onClick={onClose}>
            返回图库
          </button>
          <button
            type="button"
            className={visiblePlan ? "tool-button" : "primary-action"}
            disabled={!canCreatePlan}
            onClick={() => void generatePlan()}
          >
            {currentRequestState === "creating" || currentRequestState === "reading"
              ? "正在生成预览…"
              : visiblePlan
                ? "重新生成预览"
                : "生成预览"}
          </button>
          <div ref={setCopyExportActionContainer} className="copy-export-footer-task-actions" />
        </div>
      </footer>
    </section>
  );
}

function relativeFileName(path: string) {
  const segments = path.split(/[\\/]/);
  return segments[segments.length - 1] || path;
}

function timeStatsText(summary: OrganizationPlanV2["summary"]) {
  const parts: string[] = [];
  if (summary.filenameTimeCount > 0) {
    parts.push(`${summary.filenameTimeCount.toLocaleString()} 张用文件名时间`);
  }
  if (summary.modifiedTimeCount > 0) {
    parts.push(`${summary.modifiedTimeCount.toLocaleString()} 张用修改时间`);
  }
  if (summary.unknownTimeCount > 0) {
    parts.push(`${summary.unknownTimeCount.toLocaleString()} 张时间未知`);
  }
  return parts.length > 0 ? parts.join(" · ") : "全部使用拍摄时间";
}

function copyItemReason(item: OrganizationPlanV2["items"][number]) {
  const reasons = item.issues.map(copyIssueMessage).filter((message) => message.length > 0);
  if (item.status === "ready" && reasons.length === 0) return null;
  const prefix =
    item.status === "skipped" ? "按规则跳过" : item.status === "blocked" ? "无法复制" : "注意";
  return `${prefix}：${reasons.join("；") || "此文件未通过安全检查。"}`;
}

function copyIssueMessage(issue: CopyPlanIssue) {
  if (issue.detail.trim()) return issue.detail.trim();
  const messages: Record<string, string> = {
    target_exists: "目标文件夹已存在；复制只会创建全新的目录。",
    explicit_asset_missing: "所选文件已不在目录中。",
    source_changed_since_scan: "来源文件在上次扫描后有变化，请重新扫描。",
  };
  return messages[issue.code] ?? "此文件未通过安全检查。";
}

function unlistedPlanIssues(plan: OrganizationPlanV2) {
  return plan.summary.issues.filter(
    (issue) =>
      !plan.items.some(
        (item) =>
          item.issues.some((itemIssue) => itemIssue.code === issue.code) &&
          (issue.assetId === null || item.assetId === issue.assetId),
      ),
  );
}

function targetFolderName(path: string) {
  return (
    path
      .replace(/[\\/]+$/, "")
      .split(/[\\/]/)
      .at(-1) || path
  );
}

function targetPathPreview(parentPath: string, childName: string) {
  if (!parentPath) return "";
  const separator = parentPath.includes("\\") && !parentPath.includes("/") ? "\\" : "/";
  const parent = parentPath.replace(/[\\/]+$/, "");
  const child = childName.trim();
  return child ? `${parent}${separator}${child}` : parentPath;
}

function UserErrorBlock({ error, compact = false }: { error: UserFacingError; compact?: boolean }) {
  return (
    <div
      className={
        compact ? "organization-message is-error is-compact" : "organization-message is-error"
      }
      role="alert"
      title={error.detail}
    >
      <strong>{error.title}</strong>
      <span>{error.reason}</span>
      {error.suggestion ? (
        <span className="copy-export-error-suggestion">{error.suggestion}</span>
      ) : null}
    </div>
  );
}
