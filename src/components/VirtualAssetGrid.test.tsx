import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { fetchAssets } from "../api";
import { assetQueryFromV1, createAssetQueryV1 } from "../query";
import { emptyEffectiveClassification } from "../types";
import type { AssetListItem, AssetQueryV1 } from "../types";
import { VirtualAssetGrid } from "./VirtualAssetGrid";

vi.mock("../api", () => ({ fetchAssets: vi.fn() }));
vi.mock("./AssetCard", () => ({
  AssetCard: ({
    asset,
    onOpen,
  }: {
    asset: AssetListItem;
    onOpen: (asset: AssetListItem) => void;
  }) => (
    <button type="button" onClick={() => onOpen(asset)}>
      {asset.fileName}
    </button>
  ),
}));

const fetchAssetsMock = vi.mocked(fetchAssets);
const PAGE_SIZE = 20;
const TOTAL = 1_000;

function fixtureAsset(id: number, libraryId: number): AssetListItem {
  const fileName = `Fixture-${String(id).padStart(5, "0")}-L${libraryId}.jpg`;
  return {
    id,
    libraryId,
    absolutePath: `C:\\fixture\\${fileName}`,
    relativePath: fileName,
    fileName,
    extension: "jpg",
    fileSize: 100,
    modifiedAt: 0,
    width: 640,
    height: 480,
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
    thumbnailAvailable: true,
    brightness: null,
    contrast: null,
    toneLabel: null,
    saturation: null,
    chroma: null,
    saturationLabel: null,
    dominantColor: null,
    dominantColorCategory: null,
    colorPalette: null,
    neutralRatio: null,
    dominantColorCoverage: null,
    semanticStatus: "completed",
    semanticError: null,
    semanticAnalyzedAt: null,
    rating: 0,
    colorLabel: null,
    semanticLabels: [],
    classification: emptyEffectiveClassification(),
  };
}

function queryFor(libraryId: number): AssetQueryV1 {
  return { ...createAssetQueryV1(libraryId), page: 1, pageSize: PAGE_SIZE, sort: "file_name" };
}

function propsFor(
  queryV1: AssetQueryV1,
  queryKey: string,
  refreshKey: number,
  total: number,
  initialAssets: AssetListItem[],
) {
  return {
    query: assetQueryFromV1(queryV1),
    queryV1,
    queryKey,
    refreshKey,
    pageSize: PAGE_SIZE,
    total,
    initialAssets,
    gridColumns: 4,
    active: null,
    activeAssetId: null,
    selectedAssetIds: [],
    favoriteAssetIds: new Set<number>(),
    onStartAssetDrag: vi.fn(),
    onSelect: vi.fn(),
    onToggleSelection: vi.fn(),
    onOpen: vi.fn(),
    onClearSelection: vi.fn(),
    onUpdateRating: vi.fn(),
    onUpdateColorLabel: vi.fn(),
    onToggleFavorite: vi.fn(),
    onError: vi.fn(),
  };
}

function renderGrid(props: ReturnType<typeof propsFor>) {
  const scrollHost = document.createElement("div");
  scrollHost.className = "grid-workspace-results";
  Object.defineProperties(scrollHost, {
    clientHeight: { configurable: true, value: 600 },
    clientWidth: { configurable: true, value: 1_000 },
    scrollTop: { configurable: true, writable: true, value: 0 },
    scrollHeight: {
      configurable: true,
      get: () =>
        Number.parseFloat(
          scrollHost.querySelector<HTMLElement>(".virtual-asset-grid")?.style.height ?? "0",
        ),
    },
  });
  document.body.appendChild(scrollHost);
  const view = render(<VirtualAssetGrid {...props} />, { container: scrollHost });
  return { ...view, scrollHost };
}

beforeEach(() => {
  fetchAssetsMock.mockReset();
  vi.spyOn(window, "requestAnimationFrame").mockImplementation((callback) =>
    window.setTimeout(() => callback(0), 0),
  );
  vi.spyOn(window, "cancelAnimationFrame").mockImplementation((id) => window.clearTimeout(id));
  fetchAssetsMock.mockImplementation(async (query) => {
    const start = (query.page - 1) * query.pageSize;
    const count = Math.max(0, Math.min(query.pageSize, TOTAL - start));
    return {
      items: Array.from({ length: count }, (_, index) =>
        fixtureAsset(start + index + 1, query.libraryId ?? 0),
      ),
      total: TOTAL,
      page: query.page,
      pageSize: query.pageSize,
    };
  });
});

afterEach(() => {
  cleanup();
  document.body.replaceChildren();
  vi.restoreAllMocks();
});

describe("VirtualAssetGrid", () => {
  it("loads the actual final page while keeping only a small card window mounted", async () => {
    const queryV1 = queryFor(31);
    const initialAssets = Array.from({ length: PAGE_SIZE }, (_, index) =>
      fixtureAsset(index + 1, 31),
    );
    const { scrollHost, container } = renderGrid(
      propsFor(queryV1, "library-31", 0, TOTAL, initialAssets),
    );
    const grid = container.querySelector<HTMLElement>(".virtual-asset-grid");
    expect(grid).not.toBeNull();
    if (!grid) throw new Error("virtual grid not rendered");

    scrollHost.scrollTop = scrollHost.scrollHeight - scrollHost.clientHeight;
    await act(async () => {
      scrollHost.dispatchEvent(new Event("scroll"));
      await new Promise((resolve) => window.setTimeout(resolve, 5));
    });

    expect(
      await screen.findByRole("button", { name: "Fixture-01000-L31.jpg" }),
    ).toBeInTheDocument();
    expect(fetchAssetsMock).toHaveBeenCalledWith(
      expect.objectContaining({ page: 50, pageSize: PAGE_SIZE, libraryId: 31 }),
    );
    expect(container.querySelectorAll(".virtual-asset-grid-card-slot").length).toBeLessThan(40);
    expect(Number.parseFloat(grid.style.height)).toBeGreaterThan(50_000);
  });

  it("drops cached rows when the query and refresh epoch change", async () => {
    const firstQuery = queryFor(41);
    const firstAssets = Array.from({ length: PAGE_SIZE }, (_, index) =>
      fixtureAsset(index + 1, 41),
    );
    const view = renderGrid(propsFor(firstQuery, "library-41", 0, TOTAL, firstAssets));
    view.scrollHost.scrollTop = view.scrollHost.scrollHeight - view.scrollHost.clientHeight;
    await act(async () => {
      view.scrollHost.dispatchEvent(new Event("scroll"));
      await new Promise((resolve) => window.setTimeout(resolve, 5));
    });
    expect(
      await screen.findByRole("button", { name: "Fixture-01000-L41.jpg" }),
    ).toBeInTheDocument();

    const nextQuery = queryFor(42);
    view.rerender(
      <VirtualAssetGrid
        {...propsFor(
          nextQuery,
          "library-42",
          1,
          TOTAL,
          Array.from({ length: PAGE_SIZE }, (_, index) => fixtureAsset(index + 1, 42)),
        )}
      />,
    );

    expect(screen.queryByRole("button", { name: "Fixture-01000-L41.jpg" })).not.toBeInTheDocument();
    expect(
      await screen.findByRole("button", { name: "Fixture-01000-L42.jpg" }),
    ).toBeInTheDocument();
    expect(fetchAssetsMock).toHaveBeenCalledWith(
      expect.objectContaining({ page: 50, pageSize: PAGE_SIZE, libraryId: 42 }),
    );
  });
});
