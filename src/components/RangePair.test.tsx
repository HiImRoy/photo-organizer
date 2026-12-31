import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { RangePair } from "./RangePair";

describe("RangePair", () => {
  it("keeps two accessible handles and updates the selected minimum", () => {
    const onChange = vi.fn();
    render(
      <RangePair
        label="亮度"
        minHint="最暗"
        maxHint="最亮"
        min={null}
        max={null}
        onChange={onChange}
      />,
    );

    const minimum = screen.getByRole("slider", { name: "亮度最低百分比" });
    const maximum = screen.getByRole("slider", { name: "亮度最高百分比" });
    expect(screen.getByTestId("range-pair-亮度")).toHaveClass("compact-photo-range");
    expect(minimum).toHaveAttribute("aria-valuetext", "0%（最暗方向）");
    expect(maximum).toHaveAttribute("aria-valuetext", "100%（最亮方向）");

    fireEvent.change(minimum, { target: { value: "25" } });
    expect(onChange).toHaveBeenCalledWith(0.25, null);
  });
});
