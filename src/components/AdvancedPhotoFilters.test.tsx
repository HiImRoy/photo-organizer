import { fireEvent, render, screen, within } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import { emptyAssetFilter, type AssetFilter, type CollectionSummary } from "../types";
import { AdvancedPhotoFilters } from "./AdvancedPhotoFilters";

const collection: CollectionSummary = {
  id: 7,
  name: "旅行",
  description: "",
  createdAt: "",
  updatedAt: "",
  assetCount: 3,
  parentCollectionId: null,
  collectionKind: "manual",
  systemKey: null,
  displayOrder: 0,
};

function Harness() {
  const [filter, setFilter] = useState<AssetFilter>(emptyAssetFilter);
  return (
    <>
      <AdvancedPhotoFilters filter={filter} collections={[collection]} onFilterChange={setFilter} />
      <output data-testid="filter">{JSON.stringify(filter)}</output>
    </>
  );
}

describe("advanced photo filters", () => {
  it("keeps selected conditions visible and clears them independently or together", () => {
    render(<Harness />);
    fireEvent.click(screen.getByText("更多筛选"));
    fireEvent.change(screen.getByRole("combobox", { name: "排除收藏夹" }), {
      target: { value: "7" },
    });
    fireEvent.click(
      within(screen.getByRole("group", { name: "图片方向" })).getByRole("button", { name: "横图" }),
    );
    fireEvent.click(screen.getByRole("button", { name: "16:9" }));
    fireEvent.click(screen.getByRole("button", { name: "WEBP" }));
    fireEvent.click(screen.getByText("更多筛选"));
    expect(screen.getByRole("button", { name: "清除 排除收藏夹 旅行" })).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: "清除 横图" }));
    expect(JSON.parse(screen.getByTestId("filter").textContent!)).toMatchObject({
      excludedCollectionId: 7,
      orientations: [],
      aspectRatios: ["16:9"],
      formats: ["webp"],
    });
    fireEvent.click(screen.getByRole("button", { name: "清除全部" }));
    expect(JSON.parse(screen.getByTestId("filter").textContent!)).toMatchObject({
      excludedCollectionId: null,
      orientations: [],
      aspectRatios: [],
      formats: [],
    });
  });

  it("commits pixel bounds and supports an overnight time range", () => {
    render(<Harness />);
    fireEvent.click(screen.getByText("更多筛选"));
    const min = screen.getByLabelText("最小长边");
    fireEvent.change(min, { target: { value: "2000" } });
    fireEvent.blur(min);
    fireEvent.change(screen.getByLabelText("拍摄时段开始"), { target: { value: "22:00" } });
    fireEvent.change(screen.getByLabelText("拍摄时段结束"), { target: { value: "04:00" } });
    expect(JSON.parse(screen.getByTestId("filter").textContent!)).toMatchObject({
      minLongEdge: 2000,
      capturedTimeFrom: "22:00",
      capturedTimeTo: "04:00",
    });
    fireEvent.click(screen.getByRole("button", { name: /清除 时段 22:00–04:00/ }));
    expect(JSON.parse(screen.getByTestId("filter").textContent!)).toMatchObject({
      capturedTimeFrom: null,
      capturedTimeTo: null,
    });
  });
});
