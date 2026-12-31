import { useState } from "react";
import type { AssetQueryV1 } from "../types";
import {
  readSavedFilters,
  savedFilterFromQuery,
  writeSavedFilters,
  type SavedFilter,
} from "../savedFilters";
import "./SavedFiltersDialog.css";

export function SavedFiltersDialog({ catalogId, query, onApply, onClose }: {
  catalogId: string | null;
  query: AssetQueryV1;
  onApply: (filter: SavedFilter) => void;
  onClose: () => void;
}) {
  const [filters, setFilters] = useState(readSavedFilters);
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const visible = filters.filter((item) => item.catalogId === catalogId);
  const persist = (next: SavedFilter[]) => {
    if (!writeSavedFilters(next)) {
      setError("无法保存动态筛选，请检查本地存储。");
      return false;
    }
    setFilters(next);
    setError(null);
    return true;
  };
  return (
    <div className="modal-backdrop">
      <section className="import-library-dialog saved-filters-dialog" role="dialog" aria-modal="true" aria-label="动态筛选">
        <h2>动态筛选</h2>
        <p>保存当前筛选和排序，应用时使用当前图库。</p>
        <form onSubmit={(event) => {
          event.preventDefault();
          const trimmed = name.trim();
          if (!catalogId || !trimmed) return;
          if (visible.some((item) => item.name.toLocaleLowerCase() === trimmed.toLocaleLowerCase())) {
            setError("此名称已存在，请使用其他名称。");
            return;
          }
          if (persist([...filters, savedFilterFromQuery(catalogId, trimmed, query)])) setName("");
        }}>
          <label>筛选名称 <input autoFocus value={name} maxLength={60} onChange={(event) => setName(event.target.value)} /></label>
          <button className="primary-action" type="submit" disabled={!catalogId || !name.trim()}>保存当前筛选</button>
        </form>
        {error ? <p role="alert">{error}</p> : null}
        {visible.length ? (
          <ul>
            {visible.map((item) => (
              <li key={item.name}>
                <span>{item.name}</span>
                <button className="tool-button" type="button" onClick={() => onApply(item)}>应用</button>
                <button className="tool-button" type="button" onClick={() =>
                  persist(filters.filter((entry) => entry !== item))}>移除</button>
              </li>
            ))}
          </ul>
        ) : <p>当前图库目录尚无保存的筛选。</p>}
        <div className="dialog-actions">
          <button className="tool-button" type="button" onClick={onClose}>关闭</button>
        </div>
      </section>
    </div>
  );
}
