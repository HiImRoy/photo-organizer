import { useEffect, useRef, useState } from "react";
import {
  chooseMaintenanceDirectory,
  executeLocalMaintenance,
  previewLocalBackup,
  previewLocalRestore,
  type LocalMaintenancePlan,
} from "../backupApi";
import "./LocalMaintenanceSettings.css";

function sizeLabel(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 ** 2) return `${(bytes / 1024).toFixed(1)} KiB`;
  if (bytes < 1024 ** 3) return `${(bytes / 1024 ** 2).toFixed(1)} MiB`;
  return `${(bytes / 1024 ** 3).toFixed(2)} GiB`;
}

export function LocalMaintenanceSettings() {
  const [kind, setKind] = useState<"backup" | "restore">("backup");
  const [source, setSource] = useState<string | null>(null);
  const [parent, setParent] = useState<string | null>(null);
  const [plan, setPlan] = useState<LocalMaintenancePlan | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const previewRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (plan) previewRef.current?.scrollIntoView?.({ block: "nearest" });
  }, [plan]);

  const clearResult = () => {
    setPlan(null);
    setMessage(null);
    setError(null);
  };
  const changeKind = (next: "backup" | "restore") => {
    setKind(next);
    setSource(null);
    setParent(null);
    clearResult();
  };
  const choose = async (target: "source" | "parent") => {
    setBusy(true);
    clearResult();
    try {
      const path = await chooseMaintenanceDirectory();
      if (path) (target === "source" ? setSource : setParent)(path);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };
  const preview = async () => {
    if (!parent || (kind === "restore" && !source)) return;
    setBusy(true);
    clearResult();
    try {
      setPlan(
        kind === "backup"
          ? await previewLocalBackup(parent)
          : await previewLocalRestore(source!, parent),
      );
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };
  const execute = async () => {
    if (!plan) return;
    setBusy(true);
    setError(null);
    setMessage(null);
    try {
      await executeLocalMaintenance(plan);
      setMessage(
        `${plan.kind === "backup" ? "备份" : "恢复"}已完成，目录为 ${plan.destinationPath}`,
      );
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setPlan(null);
      setBusy(false);
    }
  };

  return (
    <section className="settings-group local-maintenance" aria-label="本地备份与恢复">
      <header className="settings-group-heading">
        <h4>本地备份与恢复</h4>
      </header>
      <div className="settings-group-content local-maintenance-content">
        <p>备份包含本地数据库、缩略图和预览图缓存，不包含原始照片、模型或日志。</p>
        <small>应用设置、当前选择和常用筛选保存在本机界面存储中，不在备份内。</small>
        <div className="local-maintenance-modes" role="group" aria-label="维护操作">
          <button
            type="button"
            disabled={busy}
            aria-pressed={kind === "backup"}
            onClick={() => changeKind("backup")}
          >
            备份
          </button>
          <button
            type="button"
            disabled={busy}
            aria-pressed={kind === "restore"}
            onClick={() => changeKind("restore")}
          >
            恢复
          </button>
        </div>
        {kind === "restore" ? (
          <div className="local-maintenance-path">
            <span>
              <strong>备份目录</strong>
              <small>{source ?? "尚未选择"}</small>
            </span>
            <button
              type="button"
              aria-label="选择备份目录"
              disabled={busy}
              onClick={() => void choose("source")}
            >
              选择
            </button>
          </div>
        ) : null}
        <div className="local-maintenance-path">
          <span>
            <strong>{kind === "backup" ? "备份位置" : "恢复位置"}</strong>
            <small>{parent ?? "尚未选择"}</small>
          </span>
          <button
            type="button"
            aria-label={kind === "backup" ? "选择备份位置" : "选择恢复位置"}
            disabled={busy}
            onClick={() => void choose("parent")}
          >
            选择
          </button>
        </div>
        <small>将在所选位置创建新目录，已有文件不会被覆盖。</small>
        {kind === "restore" ? (
          <small>
            恢复不会替换当前图库。关闭应用后，将 PHOTO_ORGANIZER_DATA_DIR
            指向恢复的新目录，再启动应用以打开该库。
          </small>
        ) : null}
        <div className="local-maintenance-actions">
          <button
            type="button"
            disabled={busy || !parent || (kind === "restore" && !source)}
            onClick={() => void preview()}
          >
            预览{kind === "backup" ? "备份" : "恢复"}
          </button>
        </div>
        {plan ? (
          <div ref={previewRef} className="local-maintenance-preview" aria-label="操作预览">
            <strong>确认{plan.kind === "backup" ? "备份" : "恢复"}</strong>
            <dl>
              <div>
                <dt>来源</dt>
                <dd>{plan.sourcePath}</dd>
              </div>
              <div>
                <dt>新目录</dt>
                <dd>{plan.destinationPath}</dd>
              </div>
              <div>
                <dt>预计内容</dt>
                <dd>
                  {plan.fileCount} 个文件 · {sizeLabel(plan.estimatedBytes)}
                </dd>
              </div>
            </dl>
            <div className="local-maintenance-actions">
              <button type="button" disabled={busy} onClick={() => setPlan(null)}>
                取消
              </button>
              <button
                type="button"
                className="local-maintenance-confirm"
                disabled={busy}
                onClick={() => void execute()}
              >
                确认{plan.kind === "backup" ? "备份" : "恢复"}
              </button>
            </div>
          </div>
        ) : null}
        {busy ? <p role="status">正在处理…</p> : null}
        {message ? <p role="status">{message}</p> : null}
        {error ? <p role="alert">{error}</p> : null}
      </div>
    </section>
  );
}
