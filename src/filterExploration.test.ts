import { describe, expect, it } from "vitest";
import { selectedColorMetric } from "./assetCardContext";
import { visualFixtureFromSearch } from "./test/visual-fixture";
import type { AssetListItem, ColorCandidate } from "./types";

// Synthetic palette areas only. No image files or model inference are used.
const samples = [
  { id: "A", cyan: 0.3, orange: 0.2 },
  { id: "B", cyan: 0.45, orange: 0.02 },
  { id: "C", cyan: 0.1, orange: 0.4 },
  { id: "D", cyan: 0.24, orange: 0.16 },
  { id: "E", cyan: null, orange: 0.3 },
  { id: "F", cyan: 0.25, orange: 0.15 },
];

function syntheticAsset(cyan: number | null, orange: number): AssetListItem {
  const base = visualFixtureFromSearch("?visual-fixture=library")!.assets[0];
  const candidate = (category: string, areaCoverage: number, rank: number): ColorCandidate => ({
    rank,
    category,
    areaCoverage,
    color: category === "cyan" ? "#00BFC0" : "#EF8020",
    saliencyCoverage: areaCoverage,
    localContrast: 0,
    chroma: 0.5,
    spatialCoherence: 0,
  });
  // Split cyan between two clusters to verify that area is accumulated.
  const coveragePalette = [candidate("orange", orange, 1)];
  if (cyan !== null)
    coveragePalette.push(candidate("cyan", cyan / 2, 2), candidate("cyan", cyan / 2, 3));
  return {
    ...base,
    colorPalette: { algorithmVersion: "synthetic", coveragePalette, prominentPalette: [] },
  };
}

function matchingIds(minCyan: number, minOrange: number) {
  return samples
    .filter(({ cyan, orange }) => {
      const asset = syntheticAsset(cyan, orange);
      const cyanArea = selectedColorMetric(asset, "cyan", "area");
      const orangeArea = selectedColorMetric(asset, "orange", "area");
      return (
        cyanArea !== null && orangeArea !== null && cyanArea >= minCyan && orangeArea >= minOrange
      );
    })
    .map(({ id }) => id);
}

describe("synthetic color area exploration", () => {
  it("requires both independently measured areas and excludes missing values", () => {
    expect(matchingIds(0.1, 0.1)).toEqual(["A", "C", "D", "F"]);
    expect(matchingIds(0.2, 0.15)).toEqual(["A", "D", "F"]);
    expect(matchingIds(0.3, 0.2)).toEqual(["A"]);
    expect(selectedColorMetric(syntheticAsset(null, 0.3), "cyan", "area")).toBeNull();
  });
});
