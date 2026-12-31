import { useEffect, useState } from "react";
import type { AssetFilter, CollectionSummary } from "../types";
import "./AdvancedPhotoFilters.css";

const orientations = [
  { value: "landscape", label: "横图" },
  { value: "portrait", label: "竖图" },
  { value: "square", label: "方图" },
] as const;
const ratios = ["1:1", "3:2", "4:3", "16:9"] as const;
const formats = ["jpg", "png", "webp"] as const;

function toggle<T>(values: readonly T[], value: T): T[] {
  return values.includes(value) ? values.filter((item) => item !== value) : [...values, value];
}

export function AdvancedPhotoFilters({
  filter,
  collections,
  onFilterChange,
}: {
  filter: AssetFilter;
  collections: CollectionSummary[];
  onFilterChange: (filter: AssetFilter) => void;
}) {
  const active: Array<{ label: string; clear: Partial<AssetFilter> }> = [];
  if (filter.excludedCollectionId != null) {
    const name =
      collections.find((item) => item.id === filter.excludedCollectionId)?.name ??
      `#${filter.excludedCollectionId}`;
    active.push({ label: `排除收藏夹 ${name}`, clear: { excludedCollectionId: null } });
  }
  for (const value of filter.orientations ?? []) {
    active.push({
      label: orientations.find((item) => item.value === value)?.label ?? value,
      clear: { orientations: (filter.orientations ?? []).filter((item) => item !== value) },
    });
  }
  for (const value of filter.aspectRatios ?? []) {
    active.push({
      label: `比例 ${value}`,
      clear: { aspectRatios: (filter.aspectRatios ?? []).filter((item) => item !== value) },
    });
  }
  for (const value of filter.formats ?? []) {
    active.push({
      label: value.toUpperCase(),
      clear: { formats: (filter.formats ?? []).filter((item) => item !== value) },
    });
  }
  if (filter.minLongEdge != null || filter.maxLongEdge != null) {
    active.push({
      label: `长边 ${filter.minLongEdge ?? "不限"}–${filter.maxLongEdge ?? "不限"} px`,
      clear: { minLongEdge: null, maxLongEdge: null },
    });
  }
  if (filter.capturedTimeFrom || filter.capturedTimeTo) {
    active.push({
      label: `时段 ${filter.capturedTimeFrom ?? "00:00"}–${filter.capturedTimeTo ?? "23:59"}`,
      clear: { capturedTimeFrom: null, capturedTimeTo: null },
    });
  }
  const update = (patch: Partial<AssetFilter>) => onFilterChange({ ...filter, ...patch });
  return (
    <section className="panel-section advanced-photo-filters" aria-label="更多筛选">
      <details>
        <summary>
          更多筛选 <span>{active.length ? `${active.length} 项` : ""}</span>
        </summary>
        <div className="advanced-photo-filter-fields">
          <label className="advanced-photo-field">
            <span>排除收藏夹</span>
            <select
              value={filter.excludedCollectionId ?? ""}
              onChange={(event) =>
                update({
                  excludedCollectionId: event.target.value ? Number(event.target.value) : null,
                })
              }
            >
              <option value="">不排除</option>
              {collections.map((item) => (
                <option key={item.id} value={item.id}>
                  {item.name}
                </option>
              ))}
            </select>
          </label>
          <div className="advanced-photo-field" role="group" aria-label="图片方向">
            <span>图片方向</span>
            <div className="advanced-photo-chips">
              {orientations.map(({ value, label }) => (
                <button
                  key={value}
                  type="button"
                  aria-pressed={(filter.orientations ?? []).includes(value)}
                  onClick={() => update({ orientations: toggle(filter.orientations ?? [], value) })}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>
          <div className="advanced-photo-field" role="group" aria-label="宽高比">
            <span>宽高比</span>
            <div className="advanced-photo-chips">
              {ratios.map((value) => (
                <button
                  key={value}
                  type="button"
                  aria-pressed={(filter.aspectRatios ?? []).includes(value)}
                  onClick={() => update({ aspectRatios: toggle(filter.aspectRatios ?? [], value) })}
                >
                  {value}
                </button>
              ))}
            </div>
            <small>横竖方向通用，容差 1%</small>
          </div>
          <div className="advanced-photo-field" role="group" aria-label="文件格式">
            <span>文件格式</span>
            <div className="advanced-photo-chips">
              {formats.map((value) => (
                <button
                  key={value}
                  type="button"
                  aria-pressed={(filter.formats ?? []).includes(value)}
                  onClick={() => update({ formats: toggle(filter.formats ?? [], value) })}
                >
                  {value.toUpperCase()}
                </button>
              ))}
            </div>
          </div>
          <div className="advanced-photo-field">
            <span>长边尺寸（像素）</span>
            <div className="advanced-photo-range">
              <PixelInput
                label="最小长边"
                value={filter.minLongEdge ?? null}
                onChange={(value) =>
                  update({
                    minLongEdge: value,
                    ...(value != null && filter.maxLongEdge != null && value > filter.maxLongEdge
                      ? { maxLongEdge: value }
                      : {}),
                  })
                }
              />
              <span>至</span>
              <PixelInput
                label="最大长边"
                value={filter.maxLongEdge ?? null}
                onChange={(value) =>
                  update({
                    maxLongEdge: value,
                    ...(value != null && filter.minLongEdge != null && value < filter.minLongEdge
                      ? { minLongEdge: value }
                      : {}),
                  })
                }
              />
            </div>
            <small>缺少尺寸的照片不会匹配。</small>
          </div>
          <div className="advanced-photo-field">
            <span>拍摄时段</span>
            <div className="advanced-photo-range">
              <input
                aria-label="拍摄时段开始"
                type="time"
                value={filter.capturedTimeFrom ?? ""}
                onChange={(event) => update({ capturedTimeFrom: event.target.value || null })}
              />
              <span>至</span>
              <input
                aria-label="拍摄时段结束"
                type="time"
                value={filter.capturedTimeTo ?? ""}
                onChange={(event) => update({ capturedTimeTo: event.target.value || null })}
              />
            </div>
            <small>按照片记录的本地时间，包含端点。结束早于开始时跨午夜，缺少时间的照片不会匹配。</small>
          </div>
        </div>
      </details>
      {active.length ? (
        <div className="advanced-photo-active" aria-label="已启用的更多筛选">
          {active.map(({ label, clear }) => (
            <button
              key={label}
              type="button"
              aria-label={`清除 ${label}`}
              onClick={() => update(clear)}
            >
              {label} ×
            </button>
          ))}
          <button
            type="button"
            onClick={() =>
              update({
                excludedCollectionId: null,
                orientations: [],
                aspectRatios: [],
                formats: [],
                minLongEdge: null,
                maxLongEdge: null,
                capturedTimeFrom: null,
                capturedTimeTo: null,
              })
            }
          >
            清除全部
          </button>
        </div>
      ) : null}
    </section>
  );
}

function PixelInput({
  label,
  value,
  onChange,
}: {
  label: string;
  value: number | null;
  onChange: (value: number | null) => void;
}) {
  const [draft, setDraft] = useState(value == null ? "" : String(value));
  useEffect(() => {
    setDraft(value == null ? "" : String(value));
  }, [value]);
  const commit = () => {
    const parsed = Number(draft);
    const next = draft === "" || !Number.isFinite(parsed) || parsed < 1 ? null : Math.round(parsed);
    setDraft(next == null ? "" : String(next));
    if (next !== value) onChange(next);
  };
  return (
    <input
      type="number"
      min="1"
      step="1"
      aria-label={label}
      placeholder="不限"
      value={draft}
      onChange={(event) => setDraft(event.target.value)}
      onBlur={commit}
      onKeyDown={(event) => {
        if (event.key === "Enter") event.currentTarget.blur();
      }}
    />
  );
}
