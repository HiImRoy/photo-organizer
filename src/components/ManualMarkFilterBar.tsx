import { useState } from "react";
import type { AssetFilter } from "../types";
import { MANUAL_COLOR_LABEL_OPTIONS } from "../types";
import { RatingStars } from "./RatingStars";
import "./ManualMarkFilterBar.css";

interface ManualMarkFilterBarProps {
  filter: AssetFilter;
  onFilterChange: (filter: AssetFilter) => void;
}

export function ManualMarkFilterBar({ filter, onFilterChange }: ManualMarkFilterBarProps) {
  const selectedRating = filter.ratings.length > 0 ? Math.max(...filter.ratings) : null;
  const [preferredComparison, setPreferredComparison] = useState<"gte" | "eq" | "lte">("gte");
  const comparison =
    selectedRating === null ? preferredComparison : (filter.ratingComparison ?? "gte");
  const unrated = selectedRating === 0 && comparison === "eq";

  return (
    <div className="manual-mark-filter-bar" role="toolbar" aria-label="人工标记筛选">
      <div className="manual-mark-filter-controls">
        <select
          className="manual-rating-comparison"
          aria-label="星级比较"
          value={comparison}
          onChange={(event) => {
            const next = event.target.value as "gte" | "eq" | "lte";
            setPreferredComparison(next);
            if (unrated && next !== "eq")
              onFilterChange({ ...filter, ratings: [], ratingComparison: "gte" });
            else if (selectedRating !== null) onFilterChange({ ...filter, ratingComparison: next });
          }}
        >
          <option value="gte">至少</option>
          <option value="eq">等于</option>
          <option value="lte">至多</option>
        </select>
        <RatingStars
          className="manual-mark-filter-group"
          value={selectedRating ?? 0}
          ariaLabel="按星级筛选"
          buttonLabel={(rating) =>
            `${rating} 星${comparison === "gte" ? "及以上" : comparison === "lte" ? "及以下" : ""}`
          }
          pressedMode="exact"
          onChange={(rating) =>
            onFilterChange({
              ...filter,
              ratings: selectedRating === rating ? [] : [rating],
              ratingComparison: comparison,
            })
          }
        />
        <button
          type="button"
          className="tool-button manual-unrated-filter"
          aria-pressed={unrated}
          onClick={() =>
            onFilterChange({
              ...filter,
              ratings: unrated ? [] : [0],
              ratingComparison: unrated ? "gte" : "eq",
            })
          }
        >
          未评级
        </button>
        <span className="manual-mark-filter-divider" aria-hidden="true" />
        <div
          className="manual-mark-filter-group manual-mark-color-group"
          role="group"
          aria-label="按色标筛选"
        >
          {MANUAL_COLOR_LABEL_OPTIONS.map((option) => {
            const active = filter.colorLabels.includes(option.id);
            return (
              <button
                type="button"
                className={active ? "is-active" : ""}
                key={option.id}
                data-manual-color-label={option.id}
                style={{ backgroundColor: option.color }}
                aria-label={option.label}
                aria-pressed={active}
                title={option.label}
                onClick={() =>
                  onFilterChange({
                    ...filter,
                    colorLabels: toggleValue(filter.colorLabels, option.id),
                    unlabeledOnly: false,
                  })
                }
              />
            );
          })}
        </div>
        <button
          type="button"
          className="tool-button manual-unlabeled-filter"
          aria-pressed={filter.unlabeledOnly === true}
          onClick={() =>
            onFilterChange({
              ...filter,
              colorLabels: [],
              unlabeledOnly: !filter.unlabeledOnly,
            })
          }
        >
          无色标
        </button>
      </div>
    </div>
  );
}

function toggleValue<T>(values: T[], value: T) {
  return values.includes(value) ? values.filter((item) => item !== value) : [...values, value];
}
