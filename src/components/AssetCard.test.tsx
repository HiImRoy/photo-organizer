import { fireEvent, render, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import type { AssetCardContext } from "../assetCardContext";
import { emptyEffectiveClassification, type AssetListItem, type ColorCandidate } from "../types";
import { AssetCard } from "./AssetCard";

function colorCandidate(rank: number, color: string, category: string): ColorCandidate {
  return {
    rank,
    color,
    category,
    areaCoverage: 0.24,
    saliencyCoverage: 0.2,
    localContrast: 0.3,
    chroma: 0.12,
    spatialCoherence: 0.75,
  };
}

function makeAsset(overrides: Partial<AssetListItem> = {}): AssetListItem {
  return {
    id: 42,
    libraryId: 1,
    absolutePath: "C:\\fixtures\\palette.jpg",
    relativePath: "palette.jpg",
    fileName: "palette.jpg",
    extension: "jpg",
    fileSize: 1024,
    modifiedAt: 0,
    width: 1600,
    height: 1200,
    orientation: 1,
    captureTime: null,
    cameraMake: null,
    cameraModel: null,
    lensModel: null,
    exposureTime: null,
    aperture: null,
    iso: null,
    focalLength: null,
    fileStatus: "present",
    scanStatus: "indexed",
    analysisStatus: "completed",
    errorMessage: null,
    thumbnailAvailable: false,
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
    rating: 0,
    colorLabel: null,
    semanticLabels: [],
    classification: emptyEffectiveClassification(),
    ...overrides,
  };
}

function renderCard(
  asset: AssetListItem,
  context: AssetCardContext | null = null,
  onAssetContextMenu?: (asset: AssetListItem, event: React.MouseEvent<HTMLElement>) => void,
) {
  return render(
    <AssetCard
      asset={asset}
      context={context}
      thumbnailProfile={{ key: "thumbnail", maxWidth: null, maxHeight: null }}
      active={false}
      selected={false}
      onSelect={vi.fn()}
      onToggleSelection={vi.fn()}
      onUpdateRating={vi.fn()}
      onUpdateColorLabel={vi.fn()}
      onAssetContextMenu={onAssetContextMenu}
      favorite={false}
      onToggleFavorite={vi.fn()}
    />,
  );
}

function getPaletteSwatches(container: HTMLElement) {
  const palette = container.querySelector<HTMLElement>(".asset-color-palette");
  expect(palette).not.toBeNull();
  expect(palette).toHaveAttribute("role", "group");
  expect(palette?.getAttribute("aria-label")).toMatch(/^自动/);
  return within(palette as HTMLElement).getAllByRole("img");
}

describe("AssetCard automatic color palette", () => {
  it("shows three prominent color dots with accessible category and hex semantics", () => {
    const asset: AssetListItem = makeAsset({
      colorPalette: {
        algorithmVersion: "test-v1",
        coveragePalette: [colorCandidate(1, "#D76A52", "orange")],
        prominentPalette: [
          colorCandidate(1, "#D76A52", "orange"),
          colorCandidate(2, "#3D78A2", "blue"),
          colorCandidate(3, "#6E8A63", "green"),
        ],
      },
    });
    const { container } = renderCard(asset);

    const swatches = getPaletteSwatches(container);
    expect(swatches).toHaveLength(3);
    expect(swatches[0]).toHaveAccessibleName("橙色 #D76A52");
    expect(swatches[0]).toHaveAttribute("data-color-category", "orange");
    expect(swatches[0]).toHaveStyle({ backgroundColor: "#D76A52" });
    expect(swatches[1]).toHaveAccessibleName("蓝色 #3D78A2");
    expect(swatches[1]).toHaveAttribute("data-color-category", "blue");
    expect(swatches[2]).toHaveAccessibleName("绿色 #6E8A63");
    expect(swatches[2]).toHaveAttribute("data-color-category", "green");
    expect(container).not.toHaveTextContent(/亮度|对比度|饱和度/);
    expect(container).not.toHaveTextContent("0.64");
  });

  it("falls back to the dominant color when no prominent candidates exist", () => {
    const asset: AssetListItem = makeAsset({
      dominantColor: "#3D78A2",
      dominantColorCategory: "blue",
      colorPalette: {
        algorithmVersion: "test-v1",
        coveragePalette: [],
        prominentPalette: [],
      },
    });
    const { container } = renderCard(asset);

    const swatches = getPaletteSwatches(container);
    expect(swatches).toHaveLength(1);
    expect(swatches[0]).toHaveAccessibleName("蓝色 #3D78A2");
    expect(swatches[0]).toHaveAttribute("data-color-category", "blue");
    expect(swatches[0]).toHaveStyle({ backgroundColor: "#3D78A2" });
  });

  it("shows one plain context value and keeps the automatic palette on its right", () => {
    const contextText = "FUJIFILM X-T5 with a long camera name that must be clipped in the card";
    const asset = makeAsset({
      classification: {
        ...emptyEffectiveClassification(),
        primaryCategory: {
          auto: "photo_portrait",
          manual: null,
          effective: "photo_portrait",
          source: "auto",
        },
      },
      colorPalette: {
        algorithmVersion: "test-v1",
        coveragePalette: [colorCandidate(1, "#D76A52", "orange")],
        prominentPalette: [colorCandidate(1, "#D76A52", "orange")],
      },
    });
    const { container } = renderCard(asset, {
      text: contextText,
      title: `相机：${contextText}`,
    });

    const contextValue = container.querySelector<HTMLElement>(".asset-context-value");
    expect(contextValue).toHaveTextContent(contextText);
    expect(contextValue).toHaveAttribute("title", `相机：${contextText}`);
    expect(contextValue).not.toHaveClass("asset-labels");
    expect(container.querySelector(".asset-labels")).not.toBeInTheDocument();
    expect(getPaletteSwatches(container)).toHaveLength(1);
  });

  it("keeps a blank context row instead of switching to semantic labels", () => {
    const asset = makeAsset({
      classification: {
        ...emptyEffectiveClassification(),
        primaryCategory: {
          auto: "photo_portrait",
          manual: null,
          effective: "photo_portrait",
          source: "auto",
        },
      },
    });
    const { container } = renderCard(asset, { text: "", title: "" });

    expect(container.querySelector(".asset-context-value")).toBeInTheDocument();
    expect(container.querySelector(".asset-context-value")).toBeEmptyDOMElement();
    expect(container.querySelector(".asset-labels")).not.toBeInTheDocument();
  });

  it("keeps current semantic labels when no context applies", () => {
    const asset = makeAsset({
      classification: {
        ...emptyEffectiveClassification(),
        primaryCategory: {
          auto: "photo_portrait",
          manual: null,
          effective: "photo_portrait",
          source: "auto",
        },
      },
    });
    const { container } = renderCard(asset);

    expect(container.querySelector(".asset-context-value")).not.toBeInTheDocument();
    expect(container.querySelector(".asset-labels")).toHaveTextContent("人像");
  });
});

describe("AssetCard context actions", () => {
  it("forwards right-clicks from the thumbnail and card controls with their asset", () => {
    const onAssetContextMenu = vi.fn();
    const asset = makeAsset();
    const { container } = renderCard(asset, null, onAssetContextMenu);
    const shell = container.querySelector<HTMLElement>(".asset-card-shell");
    const card = container.querySelector<HTMLButtonElement>(".asset-card");
    expect(shell).not.toBeNull();
    expect(card).not.toBeNull();

    fireEvent.contextMenu(card as HTMLButtonElement, { clientX: 120, clientY: 80 });
    fireEvent.contextMenu(
      within(shell as HTMLElement).getByRole("button", { name: "选择 palette.jpg" }),
    );

    expect(onAssetContextMenu).toHaveBeenCalledTimes(2);
    expect(onAssetContextMenu).toHaveBeenCalledWith(
      asset,
      expect.objectContaining({ clientX: 120, clientY: 80 }),
    );
  });
});
