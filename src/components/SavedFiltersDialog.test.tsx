import { fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createAssetQueryV1 } from "../query";
import { applySavedFilter, readSavedFilters } from "../savedFilters";
import { SavedFiltersDialog } from "./SavedFiltersDialog";

describe("dynamic filters", () => {
  beforeEach(() => window.localStorage.removeItem("photo-organizer-saved-filters-v1"));

  it("saves, applies to the current root, and removes a named filter", () => {
    const query = createAssetQueryV1(7);
    query.filter = { ...query.filter, search: "晚霞", collectionId: 8 };
    const onApply = vi.fn();
    render(<SavedFiltersDialog catalogId="catalog-a" query={query} onApply={onApply} onClose={() => {}} />);
    fireEvent.change(screen.getByRole("textbox", { name: /筛选名称/ }), { target: { value: "晚霞" } });
    fireEvent.click(screen.getByRole("button", { name: "保存当前筛选" }));
    const saved = readSavedFilters()[0];
    expect(saved.name).toBe("晚霞");
    expect(saved.filter.collectionId).toBeNull();
    const otherRoot = createAssetQueryV1(21);
    otherRoot.filter = { ...otherRoot.filter, favoriteOnly: true };
    expect(applySavedFilter(otherRoot, saved)).toMatchObject({
      libraryId: 21,
      filter: { search: "晚霞", favoriteOnly: true, collectionId: null },
    });
    fireEvent.click(screen.getByRole("button", { name: "应用" }));
    expect(onApply).toHaveBeenCalledWith(saved);
    fireEvent.click(screen.getByRole("button", { name: "移除" }));
    expect(readSavedFilters()).toEqual([]);
  });

  it("keeps names separate by catalog and reports duplicates", () => {
    const query = createAssetQueryV1();
    const { rerender } = render(<SavedFiltersDialog catalogId="catalog-a" query={query} onApply={() => {}} onClose={() => {}} />);
    const save = () => {
      fireEvent.change(screen.getByRole("textbox", { name: /筛选名称/ }), { target: { value: "风景" } });
      fireEvent.click(screen.getByRole("button", { name: "保存当前筛选" }));
    };
    save();
    save();
    expect(within(screen.getByRole("dialog")).getByRole("alert")).toHaveTextContent("此名称已存在");
    rerender(<SavedFiltersDialog catalogId="catalog-b" query={query} onApply={() => {}} onClose={() => {}} />);
    expect(screen.queryByRole("button", { name: "应用" })).toBeNull();
    save();
    expect(readSavedFilters()).toHaveLength(2);
  });
});
