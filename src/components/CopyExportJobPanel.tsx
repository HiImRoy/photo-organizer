import { createPortal } from "react-dom";
import { useEffect, useRef, useState } from "react";

import {
  cancelCopyExport,
  confirmCopyExportRollback,
  getCopyExportJob,
  getCopyExportRuntimeStatus,
  listRecentCopyExportJobs,
  preflightCopyExport,
  previewCopyExportResume,
  previewCopyExportRollback,
  reconcileCopyExportItem,
  resumeCopyExport,
  startCopyExport,
} from "../api";
import { formatBytes, formatDate } from "../format";
import { userErrorText } from "../userError";
import type {
  CopyExportJobItemView,
  CopyExportJobState,
  CopyExportJobView,
  CopyExportPreflight,
  CopyExportReconcileDecision,
  CopyExportRuntimeStatus,
  OrganizationPlanSummaryV2,
  RecentCopyExportJob,
} from "../types";

const JOB_ITEM_PAGE_SIZE = 100;
const JOB_STATUS_POLL_MS = 1000;

interface CopyExportJobPanelProps {
  plan: OrganizationPlanSummaryV2 | null;
  planGeneration: number;
  jobIpcReady: boolean;
  actionContainer?: HTMLElement | null;
}

export function CopyExportJobPanel({
  plan,
  planGeneration,
  jobIpcReady,
  actionContainer,
}: CopyExportJobPanelProps) {
  const [recentJobs, setRecentJobs] = useState<RecentCopyExportJob[]>([]);
  const [jobId, setJobId] = useState<string | null>(null);
  const [job, setJob] = useState<CopyExportJobView | null>(null);
  const [runtime, setRuntime] = useState<CopyExportRuntimeStatus | null>(null);
  const [preflight, setPreflight] = useState<CopyExportPreflight | null>(null);
  const [preflightPlanGeneration, setPreflightPlanGeneration] = useState<number | null>(null);
  const [selectedReconcile, setSelectedReconcile] = useState<
    Record<number, CopyExportReconcileDecision>
  >({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [pollRefresh, setPollRefresh] = useState(0);
  const pollGenerationRef = useRef(0);
  const actionGenerationRef = useRef(0);
  const planGenerationRef = useRef(planGeneration);
  const jobIdRef = useRef(jobId);
  const jobPageRef = useRef(1);

  useEffect(() => {
    planGenerationRef.current = planGeneration;
    jobIdRef.current = jobId;
    jobPageRef.current = job?.itemPage ?? 1;
  }, [job?.itemPage, jobId, planGeneration]);

  useEffect(() => {
    if (!jobIpcReady) return undefined;
    let active = true;
    void listRecentCopyExportJobs()
      .then((items) => {
        if (active) setRecentJobs(items);
      })
      .catch((reason: unknown) => {
        if (active) setError(messageFrom(reason));
      });
    return () => {
      active = false;
    };
  }, [jobIpcReady]);

  useEffect(() => {
    if (!jobIpcReady || !jobId) return undefined;
    let active = true;
    let timer: ReturnType<typeof setTimeout> | null = null;
    const generation = ++pollGenerationRef.current;

    const poll = async () => {
      try {
        const status = await getCopyExportRuntimeStatus(jobId);
        if (!active || generation !== pollGenerationRef.current) return;
        setRuntime(status);
        if (status?.running) {
          timer = setTimeout(() => void poll(), JOB_STATUS_POLL_MS);
          return;
        }
        const requestedPage = jobPageRef.current;
        const latestJob = await getCopyExportJob(jobId, requestedPage, JOB_ITEM_PAGE_SIZE);
        if (!active || generation !== pollGenerationRef.current) return;
        if (latestJob === null || latestJob.itemPage === jobPageRef.current) {
          setJob(latestJob);
          if (latestJob !== null) {
            setNotice((current) => (current?.startsWith("任务已启动") ? null : current));
          }
        }
        if (latestJob !== null && isCopyJobActive(latestJob.state)) {
          timer = setTimeout(() => void poll(), JOB_STATUS_POLL_MS);
        } else {
          void listRecentCopyExportJobs()
            .then((items) => {
              if (active && generation === pollGenerationRef.current) setRecentJobs(items);
            })
            .catch((reason: unknown) => {
              if (active && generation === pollGenerationRef.current) setError(messageFrom(reason));
            });
        }
      } catch (reason) {
        if (active && generation === pollGenerationRef.current) {
          setError(messageFrom(reason));
          timer = setTimeout(() => void poll(), JOB_STATUS_POLL_MS * 3);
        }
      }
    };

    void poll();
    return () => {
      active = false;
      pollGenerationRef.current += 1;
      if (timer !== null) clearTimeout(timer);
    };
  }, [jobIpcReady, jobId, pollRefresh]);

  async function refreshRecentJobs() {
    const items = await listRecentCopyExportJobs();
    setRecentJobs(items);
  }

  async function loadJob(id: string) {
    actionGenerationRef.current += 1;
    setPreflight(null);
    setPreflightPlanGeneration(null);
    setSelectedReconcile({});
    jobPageRef.current = 1;
    if (!id) {
      setJobId(null);
      setJob(null);
      setRuntime(null);
      return;
    }
    setError(null);
    setNotice(null);
    setJobId(id);
    setJob(null);
    setRuntime(null);
    setBusy(true);
    const requestGeneration = actionGenerationRef.current;
    try {
      const result = await getCopyExportJob(id, 1, JOB_ITEM_PAGE_SIZE);
      if (requestGeneration === actionGenerationRef.current && jobIdRef.current === id) {
        setJob(result);
      }
    } catch (reason) {
      if (requestGeneration === actionGenerationRef.current && jobIdRef.current === id) {
        setError(messageFrom(reason));
      }
    } finally {
      if (requestGeneration === actionGenerationRef.current) setBusy(false);
    }
  }

  async function prepare(operation: "copy" | "resume" | "rollback", resourceId: string) {
    if (!jobIpcReady || busy) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    setPreflight(null);
    setPreflightPlanGeneration(null);
    const requestGeneration = ++actionGenerationRef.current;
    const requestPlanGeneration = planGenerationRef.current;
    try {
      const preview =
        operation === "copy"
          ? await preflightCopyExport(resourceId, operation)
          : operation === "resume"
            ? await previewCopyExportResume(resourceId)
            : await previewCopyExportRollback(resourceId);
      const stillCurrent =
        requestGeneration === actionGenerationRef.current &&
        (operation === "copy"
          ? requestPlanGeneration === planGenerationRef.current
          : jobIdRef.current === resourceId);
      if (stillCurrent) {
        setPreflight(preview);
        setPreflightPlanGeneration(requestPlanGeneration);
      }
    } catch (reason) {
      if (requestGeneration === actionGenerationRef.current) setError(messageFrom(reason));
    } finally {
      if (requestGeneration === actionGenerationRef.current) setBusy(false);
    }
  }

  async function confirmPreparedOperation() {
    if (!preflight || busy) return;
    const prepared = preflight;
    if (
      (prepared.operation === "copy" &&
        (preflightPlanGeneration !== planGenerationRef.current ||
          !plan ||
          prepared.resourceId !== plan.planId ||
          prepared.planRevision !== plan.revision ||
          prepared.snapshotBlake3 !== plan.snapshotBlake3)) ||
      (prepared.operation !== "copy" && prepared.resourceId !== jobIdRef.current)
    ) {
      setPreflight(null);
      setNotice("复制范围或预览已变化；请重新检查并预览。");
      return;
    }
    // Authorization is one-use: consume it locally before making the start attempt.
    setPreflight(null);
    setBusy(true);
    setError(null);
    try {
      const result =
        prepared.operation === "copy"
          ? await startCopyExport(prepared.resourceId, prepared.authorizationToken)
          : prepared.operation === "resume"
            ? await resumeCopyExport(prepared.resourceId, prepared.authorizationToken)
            : await confirmCopyExportRollback(prepared.resourceId, prepared.authorizationToken);
      if (!result.accepted) {
        setNotice("任务未启动；请重新检查并预览后再试。旧授权已失效。");
        return;
      }
      setJob(null);
      setRuntime(null);
      jobPageRef.current = 1;
      setJobId(result.jobId);
      setPollRefresh((value) => value + 1);
      setNotice("任务已启动");
      void refreshRecentJobs().catch((reason: unknown) => {
        setError(`任务已启动，但无法刷新任务记录：${messageFrom(reason)}`);
      });
    } catch (reason) {
      setError(`${messageFrom(reason)}。请重新生成预览后重试。`);
    } finally {
      setBusy(false);
    }
  }

  async function requestCancel() {
    if (!jobId || busy) return;
    setBusy(true);
    setError(null);
    try {
      const accepted = await cancelCopyExport(jobId);
      setNotice(accepted ? "已请求停止；当前文件会安全收尾。" : "任务已不在运行。正在刷新状态。");
    } catch (reason) {
      setError(messageFrom(reason));
    } finally {
      setBusy(false);
    }
  }

  async function reconcileItem(item: CopyExportJobItemView) {
    if (!jobId || busy) return;
    const selectedJobId = jobId;
    const requestGeneration = actionGenerationRef.current;
    const decision = selectedReconcile[item.ordinal] ?? "keep_quarantined";
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await reconcileCopyExportItem(jobId, item.ordinal, decision);
      if (requestGeneration !== actionGenerationRef.current || jobIdRef.current !== selectedJobId) {
        return;
      }
      setNotice(reconcileDecisionMessage(decision));
      const latestJob = await getCopyExportJob(
        selectedJobId,
        jobPageRef.current,
        JOB_ITEM_PAGE_SIZE,
      );
      if (requestGeneration === actionGenerationRef.current && jobIdRef.current === selectedJobId) {
        setJob(latestJob);
      }
    } catch (reason) {
      if (requestGeneration === actionGenerationRef.current && jobIdRef.current === selectedJobId) {
        setError(messageFrom(reason));
      }
    } finally {
      setBusy(false);
    }
  }

  async function changeJobPage(page: number) {
    if (!job || busy || page < 1 || page > Math.ceil(job.itemTotal / job.itemPageSize)) return;
    setBusy(true);
    setError(null);
    const selectedJobId = job.jobId;
    const requestGeneration = actionGenerationRef.current;
    try {
      const nextPage = await getCopyExportJob(selectedJobId, page, JOB_ITEM_PAGE_SIZE);
      if (requestGeneration === actionGenerationRef.current && jobIdRef.current === selectedJobId) {
        jobPageRef.current = nextPage?.itemPage ?? page;
        setJob(nextPage);
      }
    } catch (reason) {
      if (requestGeneration === actionGenerationRef.current && jobIdRef.current === selectedJobId) {
        setError(messageFrom(reason));
      }
    } finally {
      if (requestGeneration === actionGenerationRef.current) setBusy(false);
    }
  }

  const progress = runtime?.progress;
  const runtimeIsRunning = runtime?.running === true;
  const completedItems =
    (runtimeIsRunning ? progress?.completedItems : undefined) ?? job?.progressCompletedItems ?? 0;
  const totalItems =
    (runtimeIsRunning ? progress?.totalItems : undefined) ?? job?.progressTotalItems ?? 0;
  const completedBytes =
    (runtimeIsRunning ? progress?.bytesProcessed : undefined) ?? job?.progressCompletedBytes ?? 0;
  const totalBytes =
    (runtimeIsRunning ? progress?.totalBytes : undefined) ?? job?.progressTotalBytes ?? 0;
  const byteProgressLabel = runtimeIsRunning ? "已处理" : "累计已复制";
  const jobCanCancel = Boolean(
    (job && ["queued", "running", "cancelling"].includes(job.state)) || runtime?.running,
  );
  const jobCanResume = Boolean(
    job &&
    ["cancelled", "partial", "failed", "interrupted", "reconcile_required"].includes(job.state),
  );
  const jobCanRollback = Boolean(
    job && ["completed", "partial", "interrupted", "reconcile_required"].includes(job.state),
  );
  const startPending = !job && notice?.startsWith("任务已启动") === true;
  const activeJob = Boolean(
    runtimeIsRunning || (job && isCopyJobActive(job.state)) || startPending,
  );
  const taskFeedbackNotice =
    notice && !notice.startsWith("任务已启动") && !notice.startsWith("已请求停止") ? notice : null;
  const currentStatus = activeJob
    ? notice?.startsWith("已请求停止")
      ? "正在停止 · 当前文件会安全收尾"
      : runtimeIsRunning && progress
        ? `${progressPhaseLabel(progress.phase)} · ${completedItems.toLocaleString()} / ${totalItems.toLocaleString()} 项`
        : job
          ? copyJobStateLabel(job.state)
          : "任务已启动"
    : plan && plan.blockedCount > 0
      ? `当前预览有 ${plan.blockedCount.toLocaleString()} 项无法复制`
      : plan && plan.skippedCount > 0
        ? `当前预览将跳过 ${plan.skippedCount.toLocaleString()} 项`
        : (taskFeedbackNotice ??
          (job
            ? job.state === "completed"
              ? `上次复制已完成 · ${completedItems.toLocaleString()} / ${totalItems.toLocaleString()} 项`
              : `${copyJobStateLabel(job.state)} · ${completedItems.toLocaleString()} / ${totalItems.toLocaleString()} 项`
            : notice));
  const activePreflight =
    preflight?.operation === "copy" &&
    (preflightPlanGeneration !== planGeneration ||
      !plan ||
      preflight.resourceId !== plan.planId ||
      preflight.planRevision !== plan.revision ||
      preflight.snapshotBlake3 !== plan.snapshotBlake3)
      ? null
      : preflight && preflight.operation !== "copy" && preflight.resourceId !== jobId
        ? null
        : preflight;
  const operationActions = (
    <div className="organization-actions copy-export-operation-actions" aria-label="复制任务操作">
      <button
        type="button"
        className="primary-action copy-export-primary"
        disabled={
          !jobIpcReady ||
          busy ||
          activeJob ||
          !plan ||
          plan.status !== "ready" ||
          plan.blockedCount > 0
        }
        onClick={() => {
          if (plan) void prepare("copy", plan.planId);
        }}
      >
        复制…
      </button>
      {jobCanCancel ? (
        <button
          type="button"
          className="tool-button"
          disabled={busy}
          onClick={() => void requestCancel()}
        >
          请求停止
        </button>
      ) : null}
    </div>
  );

  return (
    <section className="organization-job-panel" aria-label="安全复制任务">
      <div className="organization-preview-heading copy-export-job-heading">
        <div className="copy-export-task-title">
          <h2>复制任务</h2>
          {currentStatus ? <span role="status">{currentStatus}</span> : null}
        </div>
        <details className="copy-export-history-disclosure copy-export-job-history">
          <summary>任务记录</summary>
          <label className="sr-only" htmlFor="saved-copy-job">
            已保存的复制任务
          </label>
          <select
            id="saved-copy-job"
            aria-label="已保存的复制任务"
            value={jobId ?? ""}
            disabled={!jobIpcReady || busy}
            onChange={(event) => void loadJob(event.target.value)}
            className="copy-export-select"
          >
            <option value="">选择历史任务</option>
            {recentJobs.map((recent) => (
              <option key={recent.jobId} value={recent.jobId} title={recent.targetRoot}>
                {formatDate(recent.createdAt)} · {copyJobStateLabel(recent.state)} ·{" "}
                {recent.progressCompletedItems}/{recent.progressTotalItems} ·{" "}
                {targetFolderName(recent.targetRoot)}
              </option>
            ))}
          </select>
        </details>
        {actionContainer ? createPortal(operationActions, actionContainer) : operationActions}
      </div>

      {!jobIpcReady ? (
        <p className="organization-space-note" role="status">
          复制任务仅在 PhotoOrganizer 桌面应用中可用。
        </p>
      ) : null}
      {error ? (
        <div className="organization-message is-error" role="alert">
          {error}
        </div>
      ) : null}
      {jobCanResume || jobCanRollback ? (
        <details className="copy-export-secondary-actions">
          <summary>恢复或撤销任务</summary>
          <div className="organization-actions" aria-label="恢复或撤销任务">
            {jobCanResume ? (
              <button
                type="button"
                className="tool-button"
                disabled={!jobIpcReady || busy}
                onClick={() => void prepare("resume", job!.jobId)}
              >
                重新检查并恢复
              </button>
            ) : null}
            {jobCanRollback ? (
              <button
                type="button"
                className="tool-button"
                disabled={!jobIpcReady || busy}
                onClick={() => void prepare("rollback", job!.jobId)}
              >
                预览撤销
              </button>
            ) : null}
          </div>
        </details>
      ) : null}
      {runtime?.error ? (
        <div className="organization-message is-error" role="alert">
          {runtime.error}
        </div>
      ) : null}

      {job ? (
        <details className="copy-export-job-details">
          <summary>查看任务明细</summary>
          <div className="organization-summary" aria-label="复制进度">
            <Metric label="已完成" value={completedItems} />
            <Metric label="总项目" value={totalItems} />
            <Metric
              label={byteProgressLabel}
              value={completedBytes}
              display={formatBytes(completedBytes)}
            />
            <Metric label="总大小" value={totalBytes} display={formatBytes(totalBytes)} />
          </div>
          <div className="organization-mapping-table" role="table" aria-label="复制任务项目">
            <div className="organization-mapping-row is-header" role="row">
              <span role="columnheader">项目</span>
              <span role="columnheader">目标位置</span>
              <span role="columnheader">状态</span>
            </div>
            {job.items.map((item) => (
              <div className="organization-mapping-row" role="row" key={item.ordinal}>
                <span role="cell">第 {item.ordinal + 1} 项</span>
                <span role="cell" title={item.targetRelativePath}>
                  {item.targetRelativePath}
                </span>
                <span className="mapping-status" role="cell">
                  {copyItemStateLabel(item.state)}
                  {item.state === "partial" || item.state === "reconcile_required" ? (
                    <span
                      className="organization-actions"
                      aria-label={`第 ${item.ordinal + 1} 项核对操作`}
                    >
                      <select
                        aria-label={`第 ${item.ordinal + 1} 项处理方式`}
                        value={selectedReconcile[item.ordinal] ?? "keep_quarantined"}
                        disabled={busy}
                        onChange={(event) =>
                          setSelectedReconcile((current) => ({
                            ...current,
                            [item.ordinal]: event.target.value as CopyExportReconcileDecision,
                          }))
                        }
                      >
                        <option value="keep_quarantined">保留隔离</option>
                        <option value="retry_when_target_absent">目标已确认不存在后重试</option>
                        <option value="adopt_verified_complete">目标核验完成后认领</option>
                      </select>
                      <button
                        type="button"
                        className="tool-button"
                        disabled={busy}
                        onClick={() => void reconcileItem(item)}
                      >
                        核对此项
                      </button>
                    </span>
                  ) : null}
                </span>
              </div>
            ))}
          </div>
          <div className="organization-actions" aria-label="复制任务分页">
            <button
              type="button"
              className="tool-button"
              disabled={busy || job.itemPage <= 1}
              onClick={() => void changeJobPage(job.itemPage - 1)}
            >
              上一页
            </button>
            <span>
              第 {job.itemPage} / {Math.max(1, Math.ceil(job.itemTotal / job.itemPageSize))} 页 · 共{" "}
              {job.itemTotal} 项
            </span>
            <button
              type="button"
              className="tool-button"
              disabled={busy || job.itemPage >= Math.ceil(job.itemTotal / job.itemPageSize)}
              onClick={() => void changeJobPage(job.itemPage + 1)}
            >
              下一页
            </button>
          </div>
        </details>
      ) : null}

      {activePreflight ? (
        <div className="modal-backdrop">
          <section
            className="import-library-dialog"
            role="dialog"
            aria-modal="true"
            aria-label={confirmationTitle(activePreflight.operation)}
          >
            <div className="dialog-heading">
              <h2>{confirmationTitle(activePreflight.operation)}</h2>
              <button
                type="button"
                className="dialog-close"
                onClick={() => setPreflight(null)}
                aria-label="关闭"
              >
                ×
              </button>
            </div>
            {activePreflight.operation === "copy" && plan ? (
              <p>
                范围：
                {plan.scope.kind === "query"
                  ? `当前全部匹配 ${plan.matchedCount.toLocaleString()} 张`
                  : `已选 ${plan.scope.assetIds.length.toLocaleString()} 张`}
              </p>
            ) : (
              <p>
                任务：
                {job
                  ? `${copyJobStateLabel(job.state)} · ${formatDate(job.createdAt)}`
                  : "已保存任务"}
              </p>
            )}
            <p className="dialog-path">目标：{activePreflight.targetRoot}</p>
            <p>
              项目：{activePreflight.itemCount.toLocaleString()} · 预计大小：
              {formatBytes(activePreflight.estimatedBytes)}
            </p>
            <p>阻止项：{activePreflight.blockedCount.toLocaleString()}</p>
            {activePreflight.operation === "copy" ? (
              <p>不会覆盖已存在的文件，原文件保持不变。</p>
            ) : activePreflight.operation === "rollback" ? (
              <p>只会撤销本任务生成并通过核验的副本。</p>
            ) : null}
            <div className="dialog-actions">
              <button
                type="button"
                className="tool-button"
                disabled={busy}
                onClick={() => setPreflight(null)}
              >
                返回
              </button>
              <button
                type="button"
                className="primary-action"
                disabled={busy || activePreflight.blockedCount > 0}
                onClick={() => void confirmPreparedOperation()}
              >
                {busy ? "正在提交…" : confirmationButtonLabel(activePreflight.operation)}
              </button>
            </div>
          </section>
        </div>
      ) : null}
    </section>
  );
}

function Metric({ label, value, display }: { label: string; value: number; display?: string }) {
  return (
    <div className="organization-metric">
      <span>{label}</span>
      <strong>{display ?? value.toLocaleString()}</strong>
    </div>
  );
}

function isCopyJobActive(state: CopyExportJobState) {
  return ["queued", "running", "cancelling", "rolling_back"].includes(state);
}

function copyJobStateLabel(state: CopyExportJobState) {
  const labels: Record<CopyExportJobState, string> = {
    queued: "排队中",
    running: "正在复制",
    cancelling: "正在停止",
    cancelled: "已停止",
    completed: "已完成",
    partial: "部分完成",
    failed: "失败",
    interrupted: "中断待核对",
    reconcile_required: "需要核对",
    rolling_back: "正在撤销",
    rolled_back: "已撤销",
  };
  return labels[state];
}

function copyItemStateLabel(state: CopyExportJobItemView["state"]) {
  const labels: Record<CopyExportJobItemView["state"], string> = {
    pending: "等待中",
    copying: "复制中",
    copied: "已复制",
    skipped: "已跳过",
    failed: "失败",
    cancelled: "已停止",
    partial: "未完成，隔离待核对",
    reconcile_required: "隔离待核对",
    rollback_pending: "等待撤销",
    rolled_back: "已撤销",
    rollback_blocked: "撤销受阻",
  };
  return labels[state];
}

function progressPhaseLabel(phase: NonNullable<CopyExportRuntimeStatus["progress"]>["phase"]) {
  const labels = {
    preparing: "正在准备",
    verifying_source: "正在核对原文件",
    copying: "正在复制",
    rolling_back: "正在撤销生成副本",
    completed: "任务完成",
  };
  return labels[phase];
}

function confirmationTitle(operation: CopyExportPreflight["operation"]) {
  return operation === "copy"
    ? "确认复制原文件"
    : operation === "resume"
      ? "确认恢复复制任务"
      : "确认撤销生成副本";
}

function confirmationButtonLabel(operation: CopyExportPreflight["operation"]) {
  return operation === "copy" ? "确认复制" : operation === "resume" ? "确认恢复" : "确认撤销";
}

function reconcileDecisionMessage(decision: CopyExportReconcileDecision) {
  const labels: Record<CopyExportReconcileDecision, string> = {
    retry_when_target_absent: "已记录重试决定；目标仍不存在并通过校验后才会继续。",
    adopt_verified_complete: "已记录认领请求；仅完全匹配的目标会被标记为已完成。",
    keep_quarantined: "此项目仍保持隔离，文件不会被修改。",
  };
  return labels[decision];
}

function messageFrom(reason: unknown) {
  return userErrorText(reason);
}

function targetFolderName(path: string) {
  return (
    path
      .replace(/[\\/]+$/, "")
      .split(/[\\/]/)
      .at(-1) || path
  );
}
