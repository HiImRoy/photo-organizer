import { render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { visualFixtureFromSearch } from "../test/visual-fixture";
import { DetailPanel } from "./DetailPanel";

vi.mock("./ImageHistogram", () => ({
  ImageHistogram: () => <div data-testid="histogram-placeholder" />,
}));

vi.mock("./Thumbnail", () => ({
  Thumbnail: () => <div data-testid="thumbnail-placeholder" />,
}));

describe("DetailPanel", () => {
  it("shows camera data as a two-column grid with a concise shutter value", () => {
    const fixture = visualFixtureFromSearch("?visual-fixture=library");
    const sourceAsset = fixture?.assets[0];
    if (!sourceAsset) throw new Error("Expected a visual fixture asset");

    const cameraModel = "Z 8 with a deliberately long camera model name";
    const lensModel = "NIKKOR Z 24–70mm f/2.8 S with an extended model description";
    render(
      <DetailPanel
        asset={{
          ...sourceAsset,
          cameraMake: "Nikon",
          cameraModel,
          lensModel,
          focalLength: 50.123456,
          aperture: 2.799999,
          exposureTime: "0.008000000 sec",
          iso: 640,
        }}
        semanticStatus={fixture?.semanticStatus ?? null}
        subjectStatus={fixture?.subjectStatus ?? null}
        previewNavigator={null}
        onReanalyze={vi.fn()}
      />,
    );

    const section = screen.getByText("拍摄信息").closest("section");
    expect(section).not.toBeNull();
    expect(section).toHaveClass("detail-section");
    expect(section?.closest(".right-panel")).not.toBeNull();
    const properties = section?.querySelector(".camera-property-grid");
    expect(properties).toHaveClass("camera-property-grid");
    expect(
      Array.from(properties?.querySelectorAll("dt") ?? []).map((item) => item.textContent),
    ).toEqual(["相机", "镜头", "焦距", "光圈", "快门", "ISO"]);
    expect(
      Array.from(properties?.querySelectorAll("dd") ?? []).map((item) => item.textContent),
    ).toEqual([
      "Nikon Z 8 with a deliberately long camera model name",
      lensModel,
      "50.123 mm",
      "f/2.8",
      "1/125 s",
      "ISO 640",
    ]);
    expect(within(section as HTMLElement).getByText(lensModel)).toHaveAttribute("title", lensModel);
  });
});
