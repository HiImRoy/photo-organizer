import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import type { ScanProgress, SemanticProgress } from "../types";
import { PauseIcon, PlayIcon } from "./Icons";
import { ProgressPanel } from "./ProgressPanel";
import "./backgroundTaskStatus.css";

interface BackgroundTaskStatusProps {
  scanProgress: ScanProgress | null;
  semanticProgress: SemanticProgress | null;
  scanRunning: boolean;
  semanticRunning: boolean;
  cancellingScan: boolean;
  onCancelScan: () => void;
  onDismissScan: () => void;
  onPauseResumeSemantic: () => void;
  onCancelSemantic: () => void;
  semanticControlBusy?: boolean;
  scanTaskName?: string | null;
  semanticTaskName?: string | null;
}

function scanProgressRatio(progress: ScanProgress): number {
  if (progress.discovered > 0) {
    return Math.min(100, Math.round((progress.processed / progress.discovered) * 100));
  }
  return progress.stage === "discovering" ? 8 : 0;
}

function semanticProgressRatio(progress: SemanticProgress): number {
  return progress.total > 0
    ? Math.min(100, Math.round((progress.processed / progress.total) * 100))
    : 0;
}

function scanOperationLabel(progress: ScanProgress): string {
  if (progress.status === "completed") return "导入完成";
  if (progress.status === "cancelled") return "导入已取消";
  if (progress.status === "failed") return "导入失败";
  return "导入中";
}

function executionBackendLabel(backend: string | null): string {
  if (backend === "direct_ml") return "DirectML GPU";
  if (backend === "cpu") return "CPU";
  return "本地计算";
}
function semanticLabel(progress: SemanticProgress): string {
  if (progress.status === "paused") return "分析已暂停";
  if (progress.status === "interrupted") return "分析已中断";
  if (progress.status === "cancelling") return "正在停止分析";
  if (progress.status === "completed") return "分析完成";
  if (progress.status === "failed") return "分析失败";
  return "分析中";
}

interface SemanticTimingSession {
  jobId: string;
  baselineProcessed: number;
  lastProcessed: number;
  elapsedMs: number;
  sampledWork: number;
  sampleElapsedMs: number;
  activeSince: number | null;
}

interface SemanticTimingStore {
  subscribe: (listener: () => void) => () => void;
  getSnapshot: () => SemanticTimingSession | null;
  observe: (progress: SemanticProgress | null, now: number) => void;
}

function createSemanticTimingStore(): SemanticTimingStore {
  let snapshot: SemanticTimingSession | null = null;
  const listeners = new Set<() => void>();
  const publish = (next: SemanticTimingSession) => {
    snapshot = next;
    listeners.forEach((listener) => listener());
  };

  return {
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    getSnapshot: () => snapshot,
    observe(progress, now) {
      const current = snapshot;
      if (!progress) {
        if (current?.activeSince !== null && current?.activeSince !== undefined) {
          publish({
            ...current,
            elapsedMs: current.elapsedMs + Math.max(0, now - current.activeSince),
            activeSince: null,
          });
        }
        return;
      }

      const processed = Number.isFinite(progress.processed) ? Math.max(0, progress.processed) : 0;
      const isActive = semanticTimingIsActive(progress.status);
      if (!current || current.jobId !== progress.jobId || processed < current.lastProcessed) {
        publish({
          jobId: progress.jobId,
          baselineProcessed: processed,
          lastProcessed: processed,
          elapsedMs: 0,
          sampledWork: 0,
          sampleElapsedMs: 0,
          activeSince: isActive ? now : null,
        });
        return;
      }

      let elapsedMs = current.elapsedMs;
      let activeSince = current.activeSince;
      if (activeSince !== null) {
        elapsedMs += Math.max(0, now - activeSince);
        activeSince = isActive ? now : null;
      } else if (isActive) {
        activeSince = now;
      }

      let sampledWork = current.sampledWork;
      let sampleElapsedMs = current.sampleElapsedMs;
      if (processed > current.lastProcessed) {
        const nextSampledWork = processed - current.baselineProcessed;
        if (nextSampledWork > 0 && elapsedMs > 0) {
          sampledWork = nextSampledWork;
          sampleElapsedMs = elapsedMs;
        }
      }

      publish({
        ...current,
        lastProcessed: processed,
        elapsedMs,
        sampledWork,
        sampleElapsedMs,
        activeSince,
      });
    },
  };
}

function semanticTimingIsActive(status: string): boolean {
  return status === "running" || status === "cancelling";
}

function formatClock(milliseconds: number, roundUp = false): string {
  if (!Number.isFinite(milliseconds) || milliseconds < 0) return "--:--:--";
  const seconds = roundUp ? Math.ceil(milliseconds / 1000) : Math.floor(milliseconds / 1000);
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const remainder = seconds % 60;
  return [hours, minutes, remainder].map((part) => String(part).padStart(2, "0")).join(":");
}

function semanticTimingText(
  progress: SemanticProgress,
  session: SemanticTimingSession | null,
  now: number,
): string {
  if (!session || session.jobId !== progress.jobId) return "（00:00:00/--:--:--）";

  const elapsedMs =
    session.elapsedMs + (session.activeSince === null ? 0 : Math.max(0, now - session.activeSince));
  const total = progress.total;
  const processed = progress.processed;
  let remaining = "--:--:--";

  if (Number.isFinite(total) && total > 0 && Number.isFinite(processed) && processed >= total) {
    remaining = "00:00:00";
  } else if (
    Number.isFinite(total) &&
    total > 0 &&
    Number.isFinite(processed) &&
    Number.isFinite(session.sampledWork) &&
    Number.isFinite(session.sampleElapsedMs)
  ) {
    const remainingItems = total - processed;
    if (session.sampledWork > 0 && session.sampleElapsedMs > 0 && remainingItems > 0) {
      const estimateMs = (remainingItems / session.sampledWork) * session.sampleElapsedMs;
      if (Number.isFinite(estimateMs) && estimateMs >= 0) {
        remaining = formatClock(estimateMs, true);
      }
    }
  }

  return `（${formatClock(elapsedMs)}/${remaining}）`;
}

function SemanticTaskTiming({
  progress,
  store,
}: {
  progress: SemanticProgress;
  store: SemanticTimingStore;
}) {
  const [now, setNow] = useState(() => performance.now());
  const active = semanticTimingIsActive(progress.status);
  const session = useSyncExternalStore(store.subscribe, store.getSnapshot, store.getSnapshot);

  useEffect(() => {
    if (!active) return undefined;
    const timer = window.setInterval(() => setNow(performance.now()), 1000);
    return () => window.clearInterval(timer);
  }, [active, progress.jobId]);

  const text = semanticTimingText(progress, session, now);
  return (
    <span
      className="task-detail-timing"
      title="已用时间 / 预计剩余时间（按本次运行期间的处理速度估算）"
      aria-label={`已用时间和预计剩余时间 ${text}`}
    >
      {text}
    </span>
  );
}

function overallTaskProgressRatio(
  scanProgress: ScanProgress | null,
  semanticProgress: SemanticProgress | null,
): number {
  const entries: Array<{ total: number; ratio: number }> = [];
  if (scanProgress) {
    entries.push({
      total: scanProgress.discovered > 0 ? scanProgress.discovered : 100,
      ratio: scanProgressRatio(scanProgress),
    });
  }
  if (semanticProgress) {
    entries.push({
      total: semanticProgress.total > 0 ? semanticProgress.total : 100,
      ratio: semanticProgressRatio(semanticProgress),
    });
  }
  const total = entries.reduce((sum, entry) => sum + entry.total, 0);
  if (total <= 0) return 0;
  const completed = entries.reduce((sum, entry) => sum + (entry.total * entry.ratio) / 100, 0);
  return Math.min(100, Math.round((completed / total) * 100));
}

function SemanticTaskDetails({
  progress,
  taskName,
  onPauseResume,
  onCancel,
  controlBusy,
  timingStore,
}: {
  progress: SemanticProgress;
  taskName: string;
  onPauseResume: () => void;
  onCancel: () => void;
  controlBusy: boolean;
  timingStore: SemanticTimingStore;
}) {
  const percent = semanticProgressRatio(progress);
  const resumable = progress.status === "paused" || progress.status === "interrupted";
  const backendLabel = executionBackendLabel(progress.executionBackend);

  return (
    <section className="semantic-taskbar task-detail" aria-live="polite">
      <div className="task-detail-heading">
        <PlayIcon width="15" height="15" />
        <span>
          <small className="task-scope-label" title={taskName}>
            {taskName}
          </small>
          <strong>{semanticLabel(progress)}</strong>
          <small className="task-detail-info">
            <span>
              {percent}% · {progress.processed} / {progress.total} · {backendLabel} · 失败{" "}
              {progress.failed}
            </span>
            <SemanticTaskTiming progress={progress} store={timingStore} />
          </small>
          {progress.actualBatchSize != null ? (
            <small className="task-batch-info">
              当前批量上限 {progress.actualBatchSize} 张
              {progress.requestedBatchSize != null
                ? ` · 请求 ${progress.requestedBatchSize} 张`
                : ""}
            </small>
          ) : null}
          {progress.batchReductionReason ? (
            <small className="task-batch-reason">降批原因：{progress.batchReductionReason}</small>
          ) : null}
        </span>
      </div>
      <div className="task-progress">
        <i style={{ width: `${percent}%` }} />
      </div>
      <div className="task-detail-actions">
        <button
          type="button"
          onClick={onPauseResume}
          disabled={controlBusy || progress.status === "cancelling"}
        >
          {resumable ? <PlayIcon width="13" height="13" /> : <PauseIcon width="13" height="13" />}
          {resumable ? "继续" : "暂停"}
        </button>
        <button
          type="button"
          onClick={onCancel}
          disabled={controlBusy || progress.status === "cancelling"}
        >
          取消
        </button>
      </div>
    </section>
  );
}

export function BackgroundTaskStatus({
  scanProgress,
  semanticProgress,
  scanRunning,
  semanticRunning,
  cancellingScan,
  onCancelScan,
  onDismissScan,
  onPauseResumeSemantic,
  onCancelSemantic,
  semanticControlBusy = false,
  scanTaskName,
  semanticTaskName,
}: BackgroundTaskStatusProps) {
  const visibleSemanticProgress = semanticRunning ? semanticProgress : null;
  const hasTask = scanProgress !== null || visibleSemanticProgress !== null;
  const [detailsOpen, setDetailsOpen] = useState(false);

  const taskStatusRef = useRef<HTMLSpanElement | null>(null);
  const [semanticTimingStore] = useState(createSemanticTimingStore);

  useEffect(() => {
    semanticTimingStore.observe(visibleSemanticProgress, performance.now());
  }, [semanticTimingStore, visibleSemanticProgress]);

  useEffect(() => {
    if (!detailsOpen) return undefined;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setDetailsOpen(false);
    };
    const handlePointerDown = (event: PointerEvent) => {
      if (!(event.target instanceof Node) || !taskStatusRef.current?.contains(event.target)) {
        setDetailsOpen(false);
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    document.addEventListener("pointerdown", handlePointerDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
      document.removeEventListener("pointerdown", handlePointerDown);
    };
  }, [detailsOpen]);

  if (!hasTask) return null;

  const resolvedScanTaskName = scanTaskName?.trim() || "当前图库";
  const resolvedSemanticTaskName = semanticTaskName?.trim() || "当前图库";
  const ratio = overallTaskProgressRatio(scanProgress, visibleSemanticProgress);
  const taskEntries: Array<{ name: string; operation: string }> = [];
  const activeTaskEntries: Array<{ name: string; operation: string }> = [];
  if (scanProgress) {
    const entry = {
      name: resolvedScanTaskName,
      operation: scanOperationLabel(scanProgress),
    };
    taskEntries.push(entry);
    if (scanRunning) activeTaskEntries.push(entry);
  }
  if (visibleSemanticProgress) {
    const entry = {
      name: resolvedSemanticTaskName,
      operation: semanticLabel(visibleSemanticProgress),
    };
    taskEntries.push(entry);
    if (semanticRunning) activeTaskEntries.push(entry);
  }
  const taskCount = activeTaskEntries.length > 0 ? activeTaskEntries.length : taskEntries.length;
  const summaryEntries = activeTaskEntries.length > 0 ? activeTaskEntries : taskEntries;
  const taskSummary =
    taskCount > 1
      ? taskCount + "个任务正在执行"
      : (summaryEntries[0]?.name ?? "当前任务") +
        " · " +
        (summaryEntries[0]?.operation ?? "处理中");

  return (
    <span ref={taskStatusRef} className="task-status-anchor">
      <button
        className="task-status-trigger"
        type="button"
        aria-label="查看后台任务"
        aria-expanded={detailsOpen}
        aria-controls="background-task-details"
        title="查看后台任务"
        onClick={() => setDetailsOpen((current) => !current)}
      >
        <span className="task-status-copy">
          <span className="task-status-dot" aria-hidden="true" />
          <span className="task-status-summary" title={taskSummary}>
            {taskSummary}
          </span>
        </span>
        <span className="task-status-mini-track" aria-hidden="true">
          <i style={{ width: ratio + "%" }} />
        </span>
        <span className="task-status-percent">{ratio}%</span>
      </button>
      {detailsOpen ? (
        <div
          id="background-task-details"
          className="task-status-popover"
          role="dialog"
          aria-label="后台任务详情"
        >
          <div className="task-status-popover-header">
            <strong>后台任务</strong>
          </div>
          <div className="task-status-list">
            {scanProgress ? (
              <ProgressPanel
                progress={scanProgress}
                taskName={resolvedScanTaskName}
                cancelling={cancellingScan}
                onCancel={onCancelScan}
                onDismiss={onDismissScan}
              />
            ) : null}
            {visibleSemanticProgress ? (
              <SemanticTaskDetails
                progress={visibleSemanticProgress}
                taskName={resolvedSemanticTaskName}
                onPauseResume={onPauseResumeSemantic}
                onCancel={onCancelSemantic}
                controlBusy={semanticControlBusy}
                timingStore={semanticTimingStore}
              />
            ) : null}
          </div>
        </div>
      ) : null}
    </span>
  );
}
