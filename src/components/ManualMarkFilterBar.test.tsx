import { fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import { emptyAssetFilter, type AssetFilter } from "../types";
import { ManualMarkFilterBar } from "./ManualMarkFilterBar";

function FilterHarness() {
  const [filter, setFilter] = useState<AssetFilter>(emptyAssetFilter);
  return (
    <>
      <ManualMarkFilterBar filter={filter} onFilterChange={setFilter} />
      <output data-testid="filter">{JSON.stringify(filter)}</output>
    </>
  );
}

describe("manual mark filters", () => {
  it("keeps rating comparisons and unrated selection consistent", () => {
    render(<FilterHarness />);
    const current = () =>
      JSON.parse(screen.getByTestId("filter").textContent ?? "{}") as AssetFilter;
    fireEvent.change(screen.getByRole("combobox", { name: "星级比较" }), {
      target: { value: "lte" },
    });
    expect(current().ratings).toEqual([]);
    fireEvent.click(screen.getByRole("button", { name: "3 星及以下" }));
    expect(current()).toMatchObject({ ratings: [3], ratingComparison: "lte" });
    fireEvent.click(screen.getByRole("button", { name: "未评级" }));
    expect(current()).toMatchObject({ ratings: [0], ratingComparison: "eq" });
    expect(screen.getByRole("combobox", { name: "星级比较" })).toHaveValue("eq");
    fireEvent.click(screen.getByRole("button", { name: "4 星" }));
    expect(current()).toMatchObject({ ratings: [4], ratingComparison: "eq" });
    fireEvent.click(screen.getByRole("button", { name: "未评级" }));
    fireEvent.change(screen.getByRole("combobox", { name: "星级比较" }), {
      target: { value: "gte" },
    });
    expect(current().ratings).toEqual([]);
  });

  it("keeps the no-label filter exclusive with color labels", () => {
    render(<FilterHarness />);
    const current = () =>
      JSON.parse(screen.getByTestId("filter").textContent ?? "{}") as AssetFilter;
    fireEvent.click(screen.getByRole("button", { name: "红色" }));
    fireEvent.click(screen.getByRole("button", { name: "无色标" }));
    expect(current()).toMatchObject({ colorLabels: [], unlabeledOnly: true });
    fireEvent.click(screen.getByRole("button", { name: "蓝色" }));
    expect(current()).toMatchObject({ colorLabels: ["blue"], unlabeledOnly: false });
  });
});
