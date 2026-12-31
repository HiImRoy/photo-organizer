import { describe, expect, it } from "vitest";

import {
  assetContextActionIds,
  clampContextMenuPoint,
  filterContextDuplicateGroups,
} from "./assetContextMenu";

describe("asset context menu scope", () => {
  it("keeps the existing selection when the clicked asset is selected", () => {
    expect(assetContextActionIds(3, [7, 3, 7, 9])).toEqual([7, 3, 9]);
  });

  it("uses only an unselected clicked asset without changing selection", () => {
    const scopedIds = assetContextActionIds(4, [7, 3]);
    expect(scopedIds).toEqual([4]);
  });

  it("limits context duplicate review to matching groups and retains each full group", () => {
    const unrelated = { assets: [{ id: 1 }, { id: 2 }] };
    const matching = { assets: [{ id: 4 }, { id: 5 }] };
    expect(filterContextDuplicateGroups([unrelated, matching], [4])).toEqual([matching]);
  });

  it("clamps the pointer anchor inside the available viewport", () => {
    expect(
      clampContextMenuPoint(
        { x: 990, y: 790 },
        { width: 180, height: 220 },
        { width: 1000, height: 800 },
      ),
    ).toEqual({ x: 812, y: 572 });
    expect(
      clampContextMenuPoint(
        { x: 0, y: 0 },
        { width: 180, height: 220 },
        { width: 1000, height: 800 },
      ),
    ).toEqual({ x: 8, y: 8 });
  });
});
