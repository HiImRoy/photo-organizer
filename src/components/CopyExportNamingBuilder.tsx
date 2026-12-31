import { useEffect, useRef, useState } from "react";

import {
  listCopyExportNamePresets,
  previewCopyExportNames,
  saveCopyExportNamePresets,
} from "../api";
import { userErrorText } from "../userError";
import type {
  CopyExportFileNameRules,
  CopyExportInvalidCharPolicy,
  CopyExportNamePreset,
  CopyExportNamePreview,
  CopyExportNameSegment,
  CopyExportRules,
  CopyTimeSource,
  OrganizationPlanScopeV2,
} from "../types";

const SEGMENT_LABELS: Record<CopyExportNameSegment, string> = {
  capture_date: "拍摄日期",
  capture_time: "拍摄时间",
  camera: "相机型号",
  lens: "镜头型号",
  original_stem: "原文件名",
  sequence: "序号",
  rating: "星级",
  category: "分类",
};

const SEGMENT_OPTIONS = Object.keys(SEGMENT_LABELS) as CopyExportNameSegment[];

const DATE_FORMATS = ["yyyy-MM-dd", "yyyy.MM.dd", "yyyyMMdd", "yyyy年M月d日"];
const TIME_FORMATS = ["HH-mm-ss", "HHmmss", "HH点mm分"];
const SEPARATORS: { value: string; label: string }[] = [
  { value: "_", label: "下划线 _" },
  { value: "-", label: "短横线 -" },
  { value: " ", label: "空格" },
  { value: ".", label: "点 ." },
  { value: "", label: "不连接" },
];

const TIME_SOURCE_LABELS: Record<CopyTimeSource, string> = {
  exif: "拍摄时间",
  filename: "文件名时间（推测）",
  modified: "修改时间（推测）",
  unknown: "时间未知",
};

interface NamingBuilderProps {
  disabled: boolean;
  rules: CopyExportFileNameRules;
  onChange: (rules: CopyExportFileNameRules) => void;
  previewRules: CopyExportRules;
  scope: OrganizationPlanScopeV2;
  ipcReady: boolean;
}

export function CopyExportNamingBuilder({
  disabled,
  rules,
  onChange,
  previewRules,
  scope,
  ipcReady,
}: NamingBuilderProps) {
  const [presets, setPresets] = useState<CopyExportNamePreset[]>([]);
  const [selectedPresetId, setSelectedPresetId] = useState("");
  const [presetName, setPresetName] = useState("");
  const [presetNotice, setPresetNotice] = useState<string | null>(null);
  const [preview, setPreview] = useState<CopyExportNamePreview[]>([]);
  const mountedRef = useRef(true);
  const previewKey = JSON.stringify([previewRules, scope]);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    if (!ipcReady) return undefined;
    let active = true;
    void listCopyExportNamePresets()
      .then((items) => {
        if (active) setPresets(items);
      })
      .catch(() => undefined);
    return () => {
      active = false;
    };
  }, [ipcReady]);

  useEffect(() => {
    if (!ipcReady || !rules.enabled) return undefined;
    let active = true;
    const timer = window.setTimeout(() => {
      void previewCopyExportNames(scope, previewRules, 3)
        .then((items) => {
          if (active) setPreview(items);
        })
        .catch(() => {
          if (active) setPreview([]);
        });
    }, 250);
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
    // previewKey already carries both the rules and the scope.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [previewKey, ipcReady, rules.enabled]);

  // Renaming turned off means the builder's preview is irrelevant, even if a
  // stale response is still in state.
  const visiblePreview = rules.enabled && ipcReady ? preview : [];

  function patch(next: Partial<CopyExportFileNameRules>) {
    onChange({ ...rules, ...next });
  }

  function moveSegment(index: number, delta: number) {
    const target = index + delta;
    if (target < 0 || target >= rules.segments.length) return;
    const segments = [...rules.segments];
    [segments[index], segments[target]] = [segments[target], segments[index]];
    patch({ segments });
  }

  function removeSegment(index: number) {
    patch({ segments: rules.segments.filter((_, position) => position !== index) });
  }

  function addSegment(segment: CopyExportNameSegment) {
    if (rules.segments.includes(segment) && segment !== "original_stem") return;
    patch({ segments: [...rules.segments, segment] });
  }

  async function persistPresets(next: CopyExportNamePreset[]) {
    try {
      const saved = await saveCopyExportNamePresets(next);
      if (!mountedRef.current) return;
      setPresets(saved);
      setPresetNotice(null);
    } catch (reason) {
      if (mountedRef.current) setPresetNotice(userErrorText(reason));
    }
  }

  async function savePreset() {
    const name = presetName.trim();
    if (!name) {
      setPresetNotice("请先给预设起一个名字。");
      return;
    }
    const existing = presets.find((preset) => preset.name === name);
    const entry: CopyExportNamePreset = {
      id: existing?.id ?? "",
      name,
      fileName: { ...rules, enabled: true },
    };
    const next = existing
      ? presets.map((preset) => (preset.id === existing.id ? entry : preset))
      : [...presets, entry];
    await persistPresets(next);
    setPresetName("");
  }

  async function removePreset() {
    if (!selectedPresetId) return;
    await persistPresets(presets.filter((preset) => preset.id !== selectedPresetId));
    setSelectedPresetId("");
  }

  const problems = visiblePreview.filter((item) => item.problem !== null);

  return (
    <div className="copy-export-naming">
      <label className="copy-export-checkbox">
        <input
          type="checkbox"
          checked={rules.enabled}
          disabled={disabled}
          onChange={(event) => patch({ enabled: event.target.checked })}
        />
        按规则重命名文件
      </label>

      {rules.enabled ? (
        <>
          <div className="copy-export-preset-row">
            <select
              aria-label="命名预设"
              value={selectedPresetId}
              disabled={disabled}
              onChange={(event) => {
                const id = event.target.value;
                setSelectedPresetId(id);
                const preset = presets.find((item) => item.id === id);
                if (preset) onChange({ ...preset.fileName, enabled: true });
              }}
            >
              <option value="">选择预设</option>
              {presets.map((preset) => (
                <option value={preset.id} key={preset.id}>
                  {preset.name}
                </option>
              ))}
            </select>
            <input
              aria-label="新预设名称"
              className="template-input"
              placeholder="预设名称"
              value={presetName}
              disabled={disabled}
              onChange={(event) => setPresetName(event.target.value)}
            />
            <button
              type="button"
              className="tool-button"
              disabled={disabled}
              onClick={() => void savePreset()}
            >
              保存预设
            </button>
            <button
              type="button"
              className="tool-button"
              disabled={disabled || !selectedPresetId}
              onClick={() => void removePreset()}
            >
              删除
            </button>
          </div>
          {presetNotice ? (
            <p className="organization-space-note is-warning">{presetNotice}</p>
          ) : null}

          <div className="copy-export-segments" aria-label="文件名组成">
            {rules.segments.map((segment, index) => (
              <div className="copy-export-segment-row" key={`${segment}:${index}`}>
                <span className="copy-export-segment-label">{SEGMENT_LABELS[segment]}</span>
                <button
                  type="button"
                  className="tool-button"
                  disabled={disabled || index === 0}
                  onClick={() => moveSegment(index, -1)}
                  aria-label={`上移${SEGMENT_LABELS[segment]}`}
                >
                  ↑
                </button>
                <button
                  type="button"
                  className="tool-button"
                  disabled={disabled || index === rules.segments.length - 1}
                  onClick={() => moveSegment(index, 1)}
                  aria-label={`下移${SEGMENT_LABELS[segment]}`}
                >
                  ↓
                </button>
                <button
                  type="button"
                  className="tool-button"
                  disabled={disabled}
                  onClick={() => removeSegment(index)}
                  aria-label={`移除${SEGMENT_LABELS[segment]}`}
                >
                  移除
                </button>
              </div>
            ))}
            {rules.segments.length === 0 ? (
              <p className="organization-space-note">没有组成项；将保持原文件名。</p>
            ) : null}
          </div>

          <div className="copy-export-add-segment">
            <label htmlFor="copy-name-add">添加组成</label>
            <select
              id="copy-name-add"
              value=""
              disabled={disabled}
              onChange={(event) => {
                if (!event.target.value) return;
                addSegment(event.target.value as CopyExportNameSegment);
                event.target.value = "";
              }}
            >
              <option value="">选择…</option>
              {SEGMENT_OPTIONS.filter(
                (segment) => !rules.segments.includes(segment) || segment === "original_stem",
              ).map((segment) => (
                <option value={segment} key={segment}>
                  {SEGMENT_LABELS[segment]}
                </option>
              ))}
            </select>
          </div>

          <div className="organization-rule-row">
            {rules.segments.includes("capture_date") ? (
              <label>
                日期格式
                <select
                  value={rules.dateFormat}
                  disabled={disabled}
                  onChange={(event) => patch({ dateFormat: event.target.value })}
                >
                  {DATE_FORMATS.map((format) => (
                    <option value={format} key={format}>
                      {format}
                    </option>
                  ))}
                </select>
              </label>
            ) : null}
            {rules.segments.includes("capture_time") ? (
              <label>
                时间格式
                <select
                  value={rules.timeFormat}
                  disabled={disabled}
                  onChange={(event) => patch({ timeFormat: event.target.value })}
                >
                  {TIME_FORMATS.map((format) => (
                    <option value={format} key={format}>
                      {format}
                    </option>
                  ))}
                </select>
              </label>
            ) : null}
            <label>
              连接符
              <select
                value={rules.separator}
                disabled={disabled}
                onChange={(event) => patch({ separator: event.target.value })}
              >
                {SEPARATORS.map((item) => (
                  <option value={item.value} key={item.label}>
                    {item.label}
                  </option>
                ))}
              </select>
            </label>
            <label>
              非法字符
              <select
                value={rules.invalidCharPolicy}
                disabled={disabled}
                onChange={(event) =>
                  patch({ invalidCharPolicy: event.target.value as CopyExportInvalidCharPolicy })
                }
              >
                <option value="block">提示并阻止</option>
                <option value="replace">替换为下划线</option>
              </select>
            </label>
          </div>

          <div className="organization-rule-row">
            <label>
              前缀
              <input
                className="template-input"
                value={rules.prefix}
                maxLength={60}
                disabled={disabled}
                onChange={(event) => patch({ prefix: event.target.value })}
                placeholder="可留空"
              />
            </label>
            <label>
              后缀
              <input
                className="template-input"
                value={rules.suffix}
                maxLength={60}
                disabled={disabled}
                onChange={(event) => patch({ suffix: event.target.value })}
                placeholder="可留空"
              />
            </label>
          </div>

          <div className="copy-export-name-preview" aria-live="polite">
            <strong>效果预览</strong>
            {!ipcReady ? (
              <p className="organization-space-note">预览仅在桌面应用中可用。</p>
            ) : visiblePreview.length === 0 ? (
              <p className="organization-space-note">正在预览…</p>
            ) : (
              <ul>
                {visiblePreview.map((item) => (
                  <li key={item.sourceName}>
                    <span className="copy-export-name-source">{item.sourceName}</span>
                    <span aria-hidden="true"> → </span>
                    <span className="copy-export-name-target">
                      {item.problem ? "无法生成" : item.targetName}
                    </span>
                    <small className={`copy-export-time-badge is-${item.timeSource}`}>
                      {TIME_SOURCE_LABELS[item.timeSource]}
                    </small>
                  </li>
                ))}
              </ul>
            )}
            {problems.length > 0 ? (
              <p className="organization-space-note is-warning">
                {problems.length} 张示例无法按当前规则命名：{problems[0].problem}
              </p>
            ) : null}
          </div>
        </>
      ) : null}
    </div>
  );
}
