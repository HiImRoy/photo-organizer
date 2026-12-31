import type { CaptureMetadataField } from "./types";

export const CAPTURE_METADATA_FIELD_LABELS: Record<CaptureMetadataField, string> = {
  camera: "相机",
  lens: "镜头",
  focalLength: "焦距",
  shutter: "快门",
  aperture: "光圈",
  iso: "ISO",
};

/** Fallback for selected values restored from query state before a facet is loaded. */
export function captureMetadataValueLabel(field: CaptureMetadataField, value: string): string {
  if (field === "camera" || field === "lens") return value;

  const numericValue = Number(value);
  if (!Number.isFinite(numericValue)) return value;
  const formatted = compactNumber(numericValue);

  switch (field) {
    case "focalLength":
      return `${formatted} mm`;
    case "shutter": {
      if (numericValue > 0 && numericValue < 1) {
        const reciprocal = 1 / numericValue;
        const roundedReciprocal = Math.round(reciprocal);
        if (Math.abs(reciprocal - roundedReciprocal) < 0.001) {
          return `1/${roundedReciprocal} s`;
        }
      }
      return `${formatted} s`;
    }
    case "aperture":
      return `f/${formatted}`;
    case "iso":
      return `ISO ${formatted}`;
  }
}

function compactNumber(value: number): string {
  return Number(value.toPrecision(8)).toString();
}
