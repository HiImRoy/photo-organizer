import { describe, expect, it } from "vitest";

import { assetCardContextFor, captureCameraLabel, selectedColorMetric } from "./assetCardContext";
import { assetQueryFromV1, createAssetQueryV1 } from "./query";
import { CAPTURE_METADATA_FIELD_LABELS } from "./captureMetadata";
import {
  emptyCaptureMetadataFilter,
  emptyEffectiveClassification,
  type AssetFilter,
  type AssetListItem,
  type AssetQuery,
  type CaptureMetadataField,
  type ColorCandidate,
  type SortColor,
  type SortField,
} from "./types";

const emptyQuery = assetQueryFromV1(createAssetQueryV1(null));

function colorCandidate(
  rank: number,
  color: string,
  category: string,
  areaCoverage: number,
): ColorCandidate {
  return {
    rank,
    color,
    category,
    areaCoverage,
    saliencyCoverage: areaCoverage,
    localContrast: 0.3,
    chroma: 0.12,
    spatialCoherence: 0.75,
  };
}

function makeQuery(
  overrides: {
    sort?: SortField;
    sortColor?: SortColor;
    filter?: Partial<AssetFilter>;
  } = {},
): AssetQuery {
  return {
    ...emptyQuery,
    ...overrides,
    filter: {
      ...emptyQuery.filter,
      ...overrides.filter,
      captureMetadata: {
        ...emptyCaptureMetadataFilter(),
        ...overrides.filter?.captureMetadata,
      },
    },
  };
}

function makeAsset(overrides: Partial<AssetListItem> = {}): AssetListItem {
  return {
    id: 1,
    libraryId: 1,
    absolutePath: "C:\\fixtures\\context.jpg",
    relativePath: "context.jpg",
    fileName: "context.jpg",
    extension: "jpg",
    fileSize: 1024,
    modifiedAt: Date.parse("2026-08-06T09:00:00Z"),
    width: 1600,
    height: 1200,
    orientation: 1,
    captureTime: "2026-08-05T18:30:00",
    cameraMake: "FUJIFILM",
    cameraModel: "X-T5",
    lensModel: "XF 16-55mm F2.8",
    exposureTime: "1/250",
    aperture: 5.6,
    iso: 200,
    focalLength: 35,
    fileStatus: "present",
    scanStatus: "indexed",
    analysisStatus: "completed",
    errorMessage: null,
    thumbnailAvailable: true,
    brightness: 0.64,
    contrast: 0.5,
    toneLabel: null,
    saturation: 0.72,
    chroma: 0.68,
    saturationLabel: null,
    dominantColor: null,
    dominantColorCategory: null,
    colorPalette: null,
    neutralRatio: 0.12,
    dominantColorCoverage: 0.52,
    semanticStatus: "completed",
    semanticError: null,
    semanticAnalyzedAt: null,
    rating: 3,
    colorLabel: null,
    semanticLabels: [],
    classification: emptyEffectiveClassification(),
    ...overrides,
  };
}

describe("assetCardContextFor", () => {
  it("uses the first active capture-metadata field before sort and deduplicates camera names", () => {
    const query = makeQuery({
      sort: "brightness",
      filter: {
        captureMetadata: {
          ...emptyCaptureMetadataFilter(),
          camera: ["SONY A7 IV"],
          lens: ["XF 16-55mm F2.8"],
        },
      },
    });
    const cameraAsset = makeAsset({
      cameraMake: "Sony Corporation",
      cameraModel: "SONY A7 IV",
    });

    expect(assetCardContextFor(cameraAsset, query)).toEqual({
      text: "SONY A7 IV",
      title: "相机：SONY A7 IV",
    });
    expect(captureCameraLabel("Sony", "SONYa test body")).toBe("Sony SONYa test body");
  });

  it("formats all six capture metadata contexts with compact units", () => {
    const expectations: Array<[CaptureMetadataField, string]> = [
      ["camera", "FUJIFILM X-T5"],
      ["lens", "XF 16-55mm F2.8"],
      ["focalLength", "35 mm"],
      ["shutter", "1/250 s"],
      ["aperture", "f/5.6"],
      ["iso", "ISO 200"],
    ];

    for (const [field, text] of expectations) {
      const captureMetadata = { ...emptyCaptureMetadataFilter(), [field]: ["selected"] };
      expect(
        assetCardContextFor(
          makeAsset(),
          makeQuery({ sort: "brightness", filter: { captureMetadata } }),
        ),
      ).toEqual({ text, title: `${CAPTURE_METADATA_FIELD_LABELS[field]}：${text}` });
    }
  });

  it("keeps a blank row when the chosen filter value is missing", () => {
    const query = makeQuery({
      sort: "brightness",
      filter: {
        captureMetadata: {
          ...emptyCaptureMetadataFilter(),
          camera: ["Selected camera"],
          lens: ["XF 16-55mm F2.8"],
        },
      },
    });
    const missingCamera = makeAsset({ cameraMake: null, cameraModel: null });

    expect(assetCardContextFor(missingCamera, query)).toEqual({ text: "", title: "" });
  });

  it("shows the active sort value and avoids duplicating a filename", () => {
    expect(assetCardContextFor(makeAsset(), makeQuery())).toEqual({
      text: "2026/08/05",
      title: "拍摄时间：2026/08/05",
    });
    expect(assetCardContextFor(makeAsset(), makeQuery({ sort: "brightness" }))).toEqual({
      text: "64%",
      title: "亮度：64%",
    });
    expect(assetCardContextFor(makeAsset(), makeQuery({ sort: "file_name" }))).toBeNull();
  });

  it("uses date, rating, brightness, then saturation filters with filename sorting", () => {
    const asset = makeAsset({ rating: 4, brightness: 0, saturation: 0.8 });
    const filter = {
      capturedFrom: "2026-08-01",
      ratings: [4],
      brightnessMin: 0.2,
      saturationMin: 0.3,
    };
    expect(assetCardContextFor(asset, makeQuery({ sort: "file_name", filter }))).toEqual({
      text: "2026/08/05",
      title: "拍摄日期：2026/08/05",
    });
    expect(
      assetCardContextFor(
        asset,
        makeQuery({
          sort: "file_name",
          filter: { ...filter, capturedFrom: null, capturedTo: null },
        }),
      ),
    ).toEqual({ text: "4 星", title: "星级：4 星" });
    expect(
      assetCardContextFor(
        asset,
        makeQuery({
          sort: "file_name",
          filter: { ...filter, capturedFrom: null, capturedTo: null, ratings: [] },
        }),
      ),
    ).toEqual({ text: "0%", title: "亮度：0%" });
  });

  it("shows zero-valued analysis and the unrated state for a rating sort", () => {
    expect(
      assetCardContextFor(makeAsset({ brightness: 0 }), makeQuery({ sort: "brightness" })),
    ).toEqual({ text: "0%", title: "亮度：0%" });
    expect(assetCardContextFor(makeAsset({ rating: 0 }), makeQuery({ sort: "rating" }))).toEqual({
      text: "未评分",
      title: "星级：未评分",
    });
  });

  it("uses the selected palette category with the SQLite color metric arithmetic", () => {
    const coveragePalette = [
      colorCandidate(1, "#FF0000", "red", 0.2),
      colorCandidate(2, "#808080", "red", 0.3),
      ...Array.from({ length: 13 }, (_, index) => ({
        ...colorCandidate(index + 3, "#0000FF", "blue", 0.05),
      })),
      colorCandidate(16, "#12", "red", 0.4),
      colorCandidate(17, "#00FF00", "red", 0.9),
    ];
    const asset = makeAsset({
      colorPalette: {
        algorithmVersion: "test",
        coveragePalette,
        prominentPalette: [],
      },
    });

    expect(selectedColorMetric(asset, "red", "area")).toBeCloseTo(0.9);
    expect(selectedColorMetric(asset, "red", "saturation")).toBeCloseTo(0.4);
    expect(assetCardContextFor(asset, makeQuery({ sort: "color_area", sortColor: "red" }))).toEqual(
      { text: "90%", title: "颜色面积 · 红色：90%" },
    );
    expect(
      assetCardContextFor(asset, makeQuery({ sort: "color_saturation", sortColor: "red" })),
    ).toEqual({ text: "40%", title: "颜色饱和度 · 红色：40%" });
  });
});
