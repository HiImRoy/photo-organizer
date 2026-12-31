import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ComponentProps } from "react";
import { describe, expect, it, vi } from "vitest";

import { resetToneColorFilters, Sidebar } from "./Sidebar";
import { emptyAssetFilter, emptyCaptureMetadataFilter } from "../types";
import { createAssetQueryV1 } from "../query";
import { fetchSubjectCounts } from "../api";

vi.mock("../api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../api")>()),
  fetchSubjectCounts: vi.fn(),
}));

describe("subject counts", () => {
  it("requests the current scope without subject selections and updates counts", async () => {
    vi.mocked(fetchSubjectCounts).mockResolvedValue([
      { labelId: "plant", displayName: "植物", categoryGroup: "subject", assetCount: 2 },
    ]);
    const query = createAssetQueryV1();
    query.filter = {
      ...query.filter,
      capturedFrom: "2026-01-01",
      auxiliaryTags: ["plant"],
      excludedAuxiliaryTags: ["cat"],
    };
    const noop = () => {};
    const onFilterChange = vi.fn();
    const props: ComponentProps<typeof Sidebar> = {
      libraries: [],
      browseNodes: [],
      selectedLibraryId: null,
      groups: [],
      catalog: [],
      filter: query.filter,
      query,
      refreshKey: 0,
      collections: [],
      allSourceActive: true,
      favoriteSourceActive: false,
      activeCollectionId: null,
      browseRootActive: true,
      libraryPanelRatio: null,
      onLibraryPanelRatioChange: noop,
      onImportLibrary: noop,
      onCreateCollection: noop,
      onSelectLibrary: noop,
      onRescanLibrary: noop,
      onRelinkLibrary: noop,
      isRelinkDisabled: false,
      onReanalyzeLibrary: noop,
      isReanalysisDisabled: () => false,
      onOpenLibrary: noop,
      onShowLibraryInfo: noop,
      onRemoveLibrary: noop,
      onChangeLibraryParent: noop,
      assetDropTargetLibraryId: null,
      onFilterChange,
      onSelectAll: noop,
      onSelectFavorites: noop,
      onSelectCollection: noop,
      onRenameCollection: noop,
      onMoveCollection: noop,
      onDeleteCollection: noop,
    };
    render(<Sidebar {...props} />);
    await waitFor(() => expect(fetchSubjectCounts).toHaveBeenCalled());
    expect(vi.mocked(fetchSubjectCounts).mock.calls[0][0].filter).toMatchObject({
      capturedFrom: "2026-01-01",
      auxiliaryTags: [],
      excludedAuxiliaryTags: [],
    });
    await waitFor(() => expect(screen.getByRole("button", { name: /植物.*2/ })).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: "排除" }));
    fireEvent.click(screen.getByRole("button", { name: /植物.*2/ }));
    expect(onFilterChange).toHaveBeenCalledWith(
      expect.objectContaining({
        auxiliaryTags: [],
        excludedAuxiliaryTags: ["cat", "plant"],
      }),
    );
  });
});

describe("resetToneColorFilters", () => {
  it("clears tone, color and range criteria while preserving other filters", () => {
    const filter = {
      ...emptyAssetFilter,
      search: "mountain",
      primaryCategories: ["photo_landscape"],
      semanticMatch: "all" as const,
      toneLabels: ["low_key"],
      colorCategories: ["blue"],
      saturationLevels: ["high"],
      colorHueCenter: 214,
      colorHueWidth: 48,
      colorHueStrictness: 0.8,
      brightnessMin: 0.2,
      brightnessMax: 0.65,
      saturationMin: 0.4,
      saturationMax: 0.9,
      capturedFrom: "2026-01-01",
      captureMetadata: {
        ...emptyCaptureMetadataFilter(),
        camera: ["Nikon Z 8"],
      },
    };

    const reset = resetToneColorFilters(filter);

    expect(reset).toMatchObject({
      toneLabels: [],
      colorCategories: [],
      saturationLevels: [],
      colorHueCenter: null,
      colorHueWidth: null,
      colorHueStrictness: 0.5,
      brightnessMin: null,
      brightnessMax: null,
      saturationMin: null,
      saturationMax: null,
    });
    expect(reset).toMatchObject({
      search: "mountain",
      primaryCategories: ["photo_landscape"],
      semanticMatch: "all",
      capturedFrom: "2026-01-01",
      captureMetadata: { camera: ["Nikon Z 8"] },
    });
  });
});
