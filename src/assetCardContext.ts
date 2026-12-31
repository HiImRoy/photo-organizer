import {
  CAPTURE_METADATA_FIELDS,
  type AssetListItem,
  type AssetQuery,
  type CaptureMetadataField,
  type SortColor,
  type SortField,
} from "./types";
import { CAPTURE_METADATA_FIELD_LABELS, captureMetadataValueLabel } from "./captureMetadata";
import { formatPercent } from "./format";

export interface AssetCardContext {
  text: string;
  title: string;
}

const SORT_CONTEXT_LABELS: Record<SortField, string> = {
  capture_time: "拍摄时间",
  file_name: "文件名",
  modified_time: "修改时间",
  focal_length: "焦距",
  aperture: "光圈",
  iso: "ISO",
  saturation: "饱和度",
  contrast: "对比度",
  brightness: "亮度",
  rating: "星级",
  color_saturation: "颜色饱和度",
  color_area: "颜色面积",
};

/**
 * Resolve the one short value shown beside the palette on a gallery card.
 * A selected capture-metadata field wins; otherwise the active sort supplies
 * the context, with explicit filters used only while sorting by filename.
 */
export function assetCardContextFor(
  asset: AssetListItem,
  query: Pick<AssetQuery, "sort" | "sortColor" | "filter">,
): AssetCardContext | null {
  for (const field of CAPTURE_METADATA_FIELDS) {
    if ((query.filter.captureMetadata?.[field]?.length ?? 0) > 0) {
      return contextForValue(
        CAPTURE_METADATA_FIELD_LABELS[field],
        captureMetadataAssetValue(asset, field),
      );
    }
  }

  if (query.sort !== "file_name") {
    return contextForSort(asset, query.sort, query.sortColor ?? "red");
  }

  const filter = query.filter;
  if (filter.capturedFrom !== null || filter.capturedTo !== null) {
    return contextForValue("拍摄日期", formatCaptureDate(asset.captureTime));
  }
  if (filter.ratings.length > 0) {
    return contextForValue("星级", formatRating(asset.rating));
  }
  if (filter.brightnessMin !== null || filter.brightnessMax !== null) {
    return contextForValue("亮度", percentText(finiteNumber(asset.brightness)));
  }
  if (filter.saturationMin !== null || filter.saturationMax !== null) {
    return contextForValue("饱和度", percentText(finiteNumber(asset.saturation)));
  }

  return null;
}

/** Matches the SQLite sort functions for palette data available to the UI. */
export function selectedColorMetric(
  asset: AssetListItem,
  sortColor: SortColor,
  metric: "saturation" | "area",
): number | null {
  const clusters = (asset.colorPalette?.coveragePalette ?? [])
    .slice(0, 16)
    .filter(
      (candidate) =>
        candidate.category.toLowerCase() === sortColor &&
        Number.isFinite(candidate.areaCoverage) &&
        candidate.areaCoverage > 0 &&
        candidate.areaCoverage <= 1,
    );
  if (clusters.length === 0) return null;

  if (metric === "area") {
    const area = clusters.reduce((total, candidate) => total + candidate.areaCoverage, 0);
    return Number.isFinite(area) ? Math.min(1, area) : null;
  }

  const weighted = clusters.flatMap((candidate) => {
    const rgb = parseSixDigitHex(candidate.color);
    if (rgb === null) return [];
    return [{ area: candidate.areaCoverage, saturation: hslSaturationFromRgb(...rgb) }];
  });
  const area = weighted.reduce((total, candidate) => total + candidate.area, 0);
  if (area <= 0) return null;
  return (
    weighted.reduce((total, candidate) => total + candidate.area * candidate.saturation, 0) / area
  );
}

function contextForSort(
  asset: AssetListItem,
  sort: SortField,
  sortColor: SortColor,
): AssetCardContext {
  switch (sort) {
    case "capture_time":
      return contextForValue(SORT_CONTEXT_LABELS[sort], formatCaptureDate(asset.captureTime));
    case "file_name":
      return contextForValue(SORT_CONTEXT_LABELS[sort], null);
    case "modified_time":
      return contextForValue(SORT_CONTEXT_LABELS[sort], formatModifiedDate(asset.modifiedAt));
    case "focal_length":
    case "aperture":
    case "iso": {
      const field: CaptureMetadataField = sort === "focal_length" ? "focalLength" : sort;
      return contextForValue(SORT_CONTEXT_LABELS[sort], captureMetadataAssetValue(asset, field));
    }
    case "saturation":
      return contextForValue(
        SORT_CONTEXT_LABELS[sort],
        percentText(finiteNumber(asset.saturation)),
      );
    case "contrast":
      return contextForValue(SORT_CONTEXT_LABELS[sort], percentText(finiteNumber(asset.contrast)));
    case "brightness":
      return contextForValue(
        SORT_CONTEXT_LABELS[sort],
        percentText(finiteNumber(asset.brightness)),
      );
    case "rating":
      return contextForValue(SORT_CONTEXT_LABELS[sort], formatRating(asset.rating));
    case "color_saturation":
      return contextForValue(
        `${SORT_CONTEXT_LABELS[sort]} · ${sortColorLabel(sortColor)}`,
        percentText(selectedColorMetric(asset, sortColor, "saturation")),
      );
    case "color_area":
      return contextForValue(
        `${SORT_CONTEXT_LABELS[sort]} · ${sortColorLabel(sortColor)}`,
        percentText(selectedColorMetric(asset, sortColor, "area")),
      );
  }
}

function captureMetadataAssetValue(
  asset: AssetListItem,
  field: CaptureMetadataField,
): string | null {
  switch (field) {
    case "camera":
      return captureCameraLabel(asset.cameraMake, asset.cameraModel);
    case "lens":
      return normalizeText(asset.lensModel);
    case "focalLength":
      return positiveFinite(asset.focalLength) === null
        ? null
        : captureMetadataValueLabel(field, String(asset.focalLength));
    case "shutter": {
      const seconds = shutterSeconds(asset.exposureTime);
      return seconds === null ? null : captureMetadataValueLabel(field, String(seconds));
    }
    case "aperture":
      return positiveFinite(asset.aperture) === null
        ? null
        : captureMetadataValueLabel(field, String(asset.aperture));
    case "iso":
      return positiveFinite(asset.iso) === null
        ? null
        : captureMetadataValueLabel(field, String(asset.iso));
  }
}

function contextForValue(label: string, value: string | null): AssetCardContext {
  const text = value ?? "";
  return { text, title: text ? `${label}：${text}` : "" };
}

export function captureCameraLabel(
  makeValue: string | null,
  modelValue: string | null,
): string | null {
  const make = normalizeText(makeValue);
  const model = normalizeText(modelValue);
  if (make === null) return model;
  if (model === null) return make;
  return cameraModelIncludesMake(make, model) ? model : `${make} ${model}`;
}

function cameraModelIncludesMake(make: string, model: string): boolean {
  const words = make.split(" ");
  const corporateWordIndex = words.findIndex((word) => {
    const normalized = word.replace(/\.$/, "").toLowerCase();
    return ["corporation", "corp", "inc", "ltd", "limited", "company", "co"].includes(normalized);
  });
  const prefix =
    (corporateWordIndex < 0 ? words : words.slice(0, corporateWordIndex)).join(" ") || make;
  if (model.slice(0, prefix.length).toLowerCase() !== prefix.toLowerCase()) return false;
  const suffix = model.slice(prefix.length, prefix.length + 1);
  return suffix === "" || /[\s\-_/ :]/u.test(suffix);
}

function normalizeText(value: string | null): string | null {
  const normalized = value?.trim().replace(/\s+/gu, " ") ?? "";
  return normalized || null;
}

function shutterSeconds(value: string | null): number | null {
  const normalized = value?.trim().replace(/\.+$/u, "").trim() ?? "";
  if (!normalized) return null;
  const withoutUnit = normalized.replace(/\s*(?:seconds?|secs?|s)$/iu, "").trim();
  const fraction = withoutUnit.match(/^(\d+(?:\.\d+)?)\s*\/\s*(\d+(?:\.\d+)?)$/u);
  const seconds = fraction ? Number(fraction[1]) / Number(fraction[2]) : Number(withoutUnit);
  return Number.isFinite(seconds) && seconds > 0 ? seconds : null;
}

function formatCaptureDate(value: string | null): string | null {
  const match = value?.trim().match(/^(\d{4})[-/](\d{2})[-/](\d{2})/u);
  return match ? `${match[1]}/${match[2]}/${match[3]}` : null;
}

function formatModifiedDate(value: number): string | null {
  if (!Number.isFinite(value)) return null;
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return null;
  return `${date.getFullYear()}/${String(date.getMonth() + 1).padStart(2, "0")}/${String(date.getDate()).padStart(2, "0")}`;
}

function formatRating(value: number): string | null {
  if (!Number.isFinite(value) || value < 0) return null;
  return value === 0 ? "未评分" : `${value} 星`;
}

function sortColorLabel(color: SortColor): string {
  const labels: Record<SortColor, string> = {
    red: "红色",
    orange: "橙色",
    yellow: "黄色",
    green: "绿色",
    cyan: "青色",
    blue: "蓝色",
    purple: "紫色",
  };
  return labels[color];
}

function finiteNumber(value: number | null): number | null {
  return value !== null && Number.isFinite(value) ? value : null;
}

function percentText(value: number | null): string | null {
  return value === null ? null : formatPercent(value);
}

function positiveFinite(value: number | null): number | null {
  return value !== null && Number.isFinite(value) && value > 0 ? value : null;
}

function parseSixDigitHex(value: string): [number, number, number] | null {
  const match = value.match(/^#?([\da-f]{6})$/iu);
  if (!match) return null;
  return [0, 2, 4].map((index) => Number.parseInt(match[1]!.slice(index, index + 2), 16)) as [
    number,
    number,
    number,
  ];
}

function hslSaturationFromRgb(redByte: number, greenByte: number, blueByte: number): number {
  const [red, green, blue] = [redByte, greenByte, blueByte].map((channel) => channel / 255);
  const maximum = Math.max(red, green, blue);
  const minimum = Math.min(red, green, blue);
  const difference = maximum - minimum;
  if (difference <= 0) return 0;
  const lightness = (maximum + minimum) / 2;
  const denominator = 1 - Math.abs(2 * lightness - 1);
  return denominator <= 0 ? 0 : Math.max(0, Math.min(1, difference / denominator));
}
