import { memo } from "react";

import type { AssetCardContext } from "../assetCardContext";
import { classificationValueLabel } from "../classificationLabels";
import { MANUAL_COLOR_LABEL_OPTIONS, type AssetListItem, type ManualColorLabel } from "../types";
import { CheckIcon } from "./Icons";
import { RatingBadge } from "./RatingBadge";
import { RatingStars } from "./RatingStars";
import { Thumbnail } from "./Thumbnail";
import type { GridThumbnailProfile } from "./thumbnailSource";

type SelectionModifiers = {
  ctrlKey?: boolean;
  metaKey?: boolean;
  shiftKey?: boolean;
};

interface AssetCardProps {
  asset: AssetListItem;
  context?: AssetCardContext | null;
  thumbnailProfile: GridThumbnailProfile;
  active: boolean;
  selected: boolean;
  onSelect: (asset: AssetListItem, modifiers?: SelectionModifiers) => void;
  onToggleSelection: (asset: AssetListItem, modifiers?: SelectionModifiers) => void;
  onStartDrag?: (asset: AssetListItem, event: React.PointerEvent<HTMLButtonElement>) => void;
  onOpen?: (asset: AssetListItem) => void;
  onAssetContextMenu?: (asset: AssetListItem, event: React.MouseEvent<HTMLElement>) => void;
  onUpdateRating: (assetId: number, rating: number) => void;
  onUpdateColorLabel: (assetId: number, colorLabel: ManualColorLabel | null) => void;
  favorite: boolean;
  onToggleFavorite: (assetId: number) => void;
}

export const AssetCard = memo(function AssetCard({
  asset,
  context = null,
  thumbnailProfile,
  active,
  selected,
  onSelect,
  onToggleSelection,
  onStartDrag,
  onOpen,
  onAssetContextMenu,
  onUpdateRating,
  onUpdateColorLabel,
  favorite,
  onToggleFavorite,
}: AssetCardProps) {
  const primaryClassification = asset.classification.primaryCategory;
  const tileLabelCandidates: Array<{ value: string | null; kind: "primary" | "tag" }> = [
    { value: primaryClassification.manual, kind: "primary" },
    ...asset.classification.auxiliaryTags.manualAdditions.map((value) => ({
      value,
      kind: "tag" as const,
    })),
    {
      value:
        primaryClassification.effective === "photo_other" && primaryClassification.source === "auto"
          ? null
          : primaryClassification.effective,
      kind: "primary",
    },
    ...asset.classification.auxiliaryTags.effective.map((value) => ({
      value,
      kind: "tag" as const,
    })),
  ];
  const tileLabels = tileLabelCandidates
    .filter((candidate): candidate is { value: string; kind: "primary" | "tag" } =>
      Boolean(candidate.value),
    )
    .map(({ value, kind }) => classificationValueLabel(value, kind))
    .filter((label, index, labels) => labels.indexOf(label) === index)
    .slice(0, 2);
  const hasContext = context !== null;
  const prominentColors = (asset.colorPalette?.prominentPalette ?? [])
    .filter((candidate) => candidate.color.trim().length > 0)
    .slice(0, 3)
    .map((candidate, index) => ({
      key: `prominent-${candidate.rank}-${index}`,
      color: candidate.color,
      category: candidate.category,
    }));
  const cardColors =
    prominentColors.length > 0
      ? prominentColors
      : asset.dominantColor?.trim()
        ? [
            {
              key: "dominant",
              color: asset.dominantColor,
              category: asset.dominantColorCategory ?? "主色",
            },
          ]
        : [];
  const shellClassName = [
    "asset-card-shell",
    active ? "is-active" : "",
    selected ? "is-selected" : "",
    asset.rating > 0 ? "has-rating" : "",
    asset.rating > 0 ? `rating-${asset.rating}` : "",
    asset.colorLabel ? "has-color-label" : "",
    asset.colorLabel ? `color-label-${asset.colorLabel}` : "",
  ]
    .filter(Boolean)
    .join(" ");
  return (
    <div
      className={shellClassName}
      data-asset-id={asset.id}
      onContextMenu={(event) => onAssetContextMenu?.(asset, event)}
    >
      <button
        type="button"
        className={`asset-check${selected ? " is-selected" : ""}`}
        onClick={(event) => {
          event.stopPropagation();
          onToggleSelection(asset, {
            ctrlKey: event.ctrlKey,
            metaKey: event.metaKey,
            shiftKey: event.shiftKey,
          });
        }}
        aria-label={selected ? `取消选择 ${asset.fileName}` : `选择 ${asset.fileName}`}
        aria-pressed={selected}
        title={selected ? "取消选择（空格）" : "选择（空格）"}
      >
        {selected ? <CheckIcon width="14" height="14" /> : null}
      </button>
      <button
        type="button"
        className={`asset-favorite${favorite ? " is-active" : ""}`}
        onClick={(event) => {
          event.stopPropagation();
          onToggleFavorite(asset.id);
        }}
        aria-label={favorite ? `取消收藏 ${asset.fileName}` : `收藏 ${asset.fileName}`}
        aria-pressed={favorite}
        title={favorite ? "取消收藏" : "收藏"}
      >
        {favorite ? "♥" : "♡"}
      </button>
      <div className="asset-card-frame">
        <button
          type="button"
          className={`asset-card${selected ? " is-selected" : ""}`}
          onClick={(event) =>
            onSelect(asset, {
              ctrlKey: event.ctrlKey,
              metaKey: event.metaKey,
              shiftKey: event.shiftKey,
            })
          }
          onPointerDown={(event) => onStartDrag?.(asset, event)}
          onDoubleClick={(event) => {
            event.preventDefault();
            event.stopPropagation();
            onSelect(asset);
            onOpen?.(asset);
          }}
          aria-current={active ? "true" : undefined}
          aria-label={asset.fileName}
          title={asset.fileName}
          aria-keyshortcuts="Space"
        >
          <div className="asset-image-wrap">
            <Thumbnail asset={asset} profile={thumbnailProfile} />
            {asset.fileStatus === "missing" ? (
              <span className="asset-alert">源文件缺失</span>
            ) : null}
            {asset.semanticStatus === "failed" ? (
              <span className="asset-alert">分析失败</span>
            ) : null}
            <RatingBadge rating={asset.rating} className="asset-rating-badge" />
          </div>
          <div className="asset-card-body">
            <div className="asset-title-row">
              <span className="asset-title" title={asset.fileName}>
                {asset.fileName}
              </span>
            </div>
            {hasContext || tileLabels.length > 0 || cardColors.length > 0 ? (
              <div className="asset-secondary-row">
                {hasContext ? (
                  <span className="asset-context-value" title={context.title || undefined}>
                    {context.text}
                  </span>
                ) : tileLabels.length > 0 ? (
                  <div className="asset-labels">
                    {tileLabels.map((label) => (
                      <span key={label}>{label}</span>
                    ))}
                  </div>
                ) : null}
                {cardColors.length > 0 ? (
                  <div className="asset-color-palette" role="group" aria-label="自动色盘">
                    {cardColors.map(({ key, category, color }) => {
                      const label = `${classificationValueLabel(category, "color")} ${color}`;
                      return (
                        <span
                          key={key}
                          className="color-swatch"
                          role="img"
                          aria-label={label}
                          title={label}
                          data-color-category={category}
                          style={{ backgroundColor: color }}
                        />
                      );
                    })}
                  </div>
                ) : null}
              </div>
            ) : null}
          </div>
        </button>
        <div
          className="asset-mark-controls"
          aria-label={`人工标记 ${asset.fileName}`}
          onPointerDown={(event) => event.stopPropagation()}
          onClick={(event) => event.stopPropagation()}
        >
          <RatingStars
            className="asset-rating-controls"
            value={asset.rating}
            ariaLabel="星级"
            buttonLabel={(rating) => `${rating} 星`}
            onChange={(rating) => onUpdateRating(asset.id, asset.rating === rating ? 0 : rating)}
          />
          <div className="asset-color-label-controls" role="group" aria-label="色标">
            {MANUAL_COLOR_LABEL_OPTIONS.map((option) => {
              const isActive = asset.colorLabel === option.id;
              return (
                <button
                  type="button"
                  key={option.id}
                  className={isActive ? "is-active" : ""}
                  data-manual-color-label={option.id}
                  style={{ backgroundColor: option.color }}
                  aria-label={option.label}
                  aria-pressed={isActive}
                  onClick={() => onUpdateColorLabel(asset.id, isActive ? null : option.id)}
                />
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
});
