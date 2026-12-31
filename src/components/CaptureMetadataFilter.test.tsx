import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { emptyAssetFilter, type AssetFilter, type CaptureMetadataOption } from "../types";
import { createAssetQueryV1 } from "../query";

const api = vi.hoisted(() => ({ fetchCaptureMetadataOptions: vi.fn() }));
vi.mock("../api", () => api);

import { CaptureMetadataFilter } from "./CaptureMetadataFilter";

const cameraOptions: CaptureMetadataOption[] = [
  { value: "Canon EOS R5", label: "Canon EOS R5", assetCount: 4 },
  { value: "SONY ILCE-7M4", label: "SONY ILCE-7M4", assetCount: 2 },
];

beforeEach(() => {
  api.fetchCaptureMetadataOptions.mockReset();
});

function renderFilter({
  filter = emptyAssetFilter,
  onFilterChange = vi.fn(),
  includeOutsideButton = false,
}: {
  filter?: AssetFilter;
  onFilterChange?: (filter: AssetFilter) => void;
  includeOutsideButton?: boolean;
} = {}) {
  const query = createAssetQueryV1(7);
  const renderTree = (includeBlockingDialog = false) => (
    <div className="photo-app">
      <section className="sidebar-filter-module">
        <div className="sidebar-filter-area">
          <CaptureMetadataFilter
            query={{ ...query, filter }}
            filter={filter}
            refreshKey={0}
            onFilterChange={onFilterChange}
          />
        </div>
      </section>
      {includeOutsideButton ? <button type="button">Outside target</button> : null}
      {includeBlockingDialog ? (
        <section role="dialog" aria-modal="true" aria-label="Blocking dialog">
          <button type="button">Dialog control</button>
        </section>
      ) : null}
    </div>
  );
  const view = render(renderTree());
  return {
    ...view,
    query,
    onFilterChange,
    renderWithBlockingDialog: () => view.rerender(renderTree(true)),
  };
}

describe("CaptureMetadataFilter", () => {
  it("loads only the expanded field and keeps stable counts as that field changes", async () => {
    const user = userEvent.setup();
    api.fetchCaptureMetadataOptions.mockResolvedValue(cameraOptions);
    const filter: AssetFilter = {
      ...emptyAssetFilter,
      capturedFrom: "2026-01-01",
      captureMetadata: {
        ...emptyAssetFilter.captureMetadata!,
        camera: ["Older camera"],
        lens: ["RF 50mm F1.2"],
      },
    };
    const onFilterChange = vi.fn();
    const { query, rerender } = renderFilter({ filter, onFilterChange });
    expect(api.fetchCaptureMetadataOptions).not.toHaveBeenCalled();

    const cameraButton = screen.getByRole("button", { name: /相机/ });
    await user.click(cameraButton);
    expect(cameraButton).toHaveFocus();
    await waitFor(() => expect(api.fetchCaptureMetadataOptions).toHaveBeenCalledTimes(1));

    const [facetQuery, field] = api.fetchCaptureMetadataOptions.mock.calls[0] as [
      ReturnType<typeof createAssetQueryV1>,
      string,
    ];
    expect(field).toBe("camera");
    expect(facetQuery.filter.captureMetadata?.camera).toEqual([]);
    expect(facetQuery.filter.captureMetadata?.lens).toEqual(["RF 50mm F1.2"]);
    expect(facetQuery.filter.capturedFrom).toBe("2026-01-01");
    expect(facetQuery).toMatchObject({ page: 1, sort: "capture_time", direction: "desc" });

    await user.click(await screen.findByRole("button", { name: /Canon EOS R5/ }));
    expect(onFilterChange).toHaveBeenLastCalledWith(
      expect.objectContaining({
        captureMetadata: expect.objectContaining({
          camera: ["Older camera", "Canon EOS R5"],
          lens: ["RF 50mm F1.2"],
        }),
      }),
    );

    const nextFilter = {
      ...filter,
      captureMetadata: {
        ...filter.captureMetadata!,
        camera: ["Older camera", "Canon EOS R5"],
      },
    };
    rerender(
      <div className="photo-app">
        <section className="sidebar-filter-module">
          <div className="sidebar-filter-area">
            <CaptureMetadataFilter
              query={{ ...query, filter: nextFilter, page: 3, sort: "file_name", direction: "asc" }}
              filter={nextFilter}
              refreshKey={0}
              onFilterChange={onFilterChange}
            />
          </div>
        </section>
      </div>,
    );
    expect(api.fetchCaptureMetadataOptions).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { name: /Canon EOS R5/ })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  });

  it("keeps selected values removable while options are loading", () => {
    api.fetchCaptureMetadataOptions.mockReturnValue(
      new Promise((resolve) => window.setTimeout(() => resolve([]), 50)),
    );
    const filter: AssetFilter = {
      ...emptyAssetFilter,
      captureMetadata: { ...emptyAssetFilter.captureMetadata!, camera: ["Missing value"] },
    };
    const onFilterChange = vi.fn();
    renderFilter({ filter, onFilterChange });

    fireEvent.click(screen.getByRole("button", { name: /相机/ }));
    expect(screen.getByRole("status")).toHaveTextContent("正在加载选项");
    fireEvent.click(screen.getByRole("button", { name: "移除相机筛选：Missing value" }));
    expect(onFilterChange).toHaveBeenLastCalledWith(
      expect.objectContaining({ captureMetadata: expect.objectContaining({ camera: [] }) }),
    );
  });

  it("keeps zero-count selected values visible and offers field and section clear actions", async () => {
    const user = userEvent.setup();
    api.fetchCaptureMetadataOptions.mockResolvedValue([]);
    const filter: AssetFilter = {
      ...emptyAssetFilter,
      captureMetadata: { ...emptyAssetFilter.captureMetadata!, camera: ["Retired camera"] },
    };
    const onFilterChange = vi.fn();
    renderFilter({ filter, onFilterChange });

    await user.click(screen.getByRole("button", { name: /相机/ }));
    const option = await screen.findByRole("button", { name: /Retired camera/ });
    expect(option).toHaveAttribute("aria-pressed", "true");
    expect(option).toHaveTextContent("0");

    await user.click(screen.getByRole("button", { name: "清除相机筛选" }));
    expect(onFilterChange).toHaveBeenLastCalledWith(
      expect.objectContaining({ captureMetadata: expect.objectContaining({ camera: [] }) }),
    );
    await user.click(screen.getByRole("button", { name: "清除全部拍摄参数筛选" }));
    expect(onFilterChange).toHaveBeenLastCalledWith(
      expect.objectContaining({ captureMetadata: emptyAssetFilter.captureMetadata }),
    );
  });

  it("supports retry after an error and type-to-filter for longer value lists", async () => {
    const user = userEvent.setup();
    api.fetchCaptureMetadataOptions
      .mockRejectedValueOnce(new Error("database is unavailable"))
      .mockResolvedValueOnce(
        Array.from({ length: 16 }, (_, index) => ({
          value: `Camera ${index + 1}`,
          label: `Camera ${index + 1}`,
          assetCount: index,
        })),
      );
    renderFilter();

    await user.click(screen.getByRole("button", { name: /相机/ }));
    expect(await screen.findByRole("alert")).toHaveTextContent("选项加载失败");
    await user.click(screen.getByRole("button", { name: "重试" }));
    const search = await screen.findByRole("searchbox", { name: "搜索相机选项" });
    expect(api.fetchCaptureMetadataOptions).toHaveBeenCalledTimes(2);

    fireEvent.change(search, { target: { value: "Camera 16" } });
    expect(screen.getByRole("button", { name: /Camera 16/ })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Camera 15/ })).not.toBeInTheDocument();
  });

  it("keeps the options region in the app portal and closes from its trigger, close action, and outside pointer", async () => {
    const user = userEvent.setup();
    api.fetchCaptureMetadataOptions.mockResolvedValue(cameraOptions);
    const { container } = renderFilter({ includeOutsideButton: true });
    const cameraButton = screen.getByRole("button", { name: /相机/ });

    await user.click(cameraButton);
    const region = await screen.findByRole("region", { name: "相机选项" });
    expect(region.closest(".photo-app")).toBe(container.querySelector(".photo-app"));

    await user.click(cameraButton);
    expect(screen.queryByRole("region", { name: "相机选项" })).not.toBeInTheDocument();

    await user.click(cameraButton);
    await user.click(screen.getByRole("button", { name: "关闭拍摄参数选项" }));
    expect(cameraButton).toHaveFocus();
    expect(screen.queryByRole("region", { name: "相机选项" })).not.toBeInTheDocument();

    await user.click(cameraButton);
    fireEvent.pointerDown(screen.getByRole("button", { name: "Outside target" }));
    expect(screen.queryByRole("region", { name: "相机选项" })).not.toBeInTheDocument();
  });

  it("routes keyboard Escape to the drawer first, restores trigger focus, and leaves blocking dialogs alone", async () => {
    const user = userEvent.setup();
    api.fetchCaptureMetadataOptions.mockResolvedValue(cameraOptions);
    const { renderWithBlockingDialog } = renderFilter();
    const cameraButton = screen.getByRole("button", { name: /相机/ });
    cameraButton.focus();
    await user.keyboard("{Enter}");
    const region = await screen.findByRole("region", { name: "相机选项" });
    expect(region).toHaveFocus();

    renderWithBlockingDialog();
    const dialogControl = screen.getByRole("button", { name: "Dialog control" });
    const dialogEscape = new KeyboardEvent("keydown", {
      key: "Escape",
      bubbles: true,
      cancelable: true,
    });
    act(() => dialogControl.dispatchEvent(dialogEscape));
    expect(dialogEscape.defaultPrevented).toBe(false);
    expect(region).toBeInTheDocument();

    const drawerEscape = new KeyboardEvent("keydown", {
      key: "Escape",
      bubbles: true,
      cancelable: true,
    });
    act(() => document.dispatchEvent(drawerEscape));
    expect(drawerEscape.defaultPrevented).toBe(true);
    expect(screen.queryByRole("region", { name: "相机选项" })).not.toBeInTheDocument();
    expect(cameraButton).toHaveFocus();
  });

  it("anchors to the filter module edge and dismisses when the trigger scrolls out of view", async () => {
    const user = userEvent.setup();
    api.fetchCaptureMetadataOptions.mockResolvedValue(cameraOptions);
    const { container } = renderFilter();
    const cameraButton = screen.getByRole("button", { name: /相机/ });
    const sidebarModule = container.querySelector<HTMLElement>(".sidebar-filter-module");
    const scrollArea = container.querySelector<HTMLElement>(".sidebar-filter-area");
    expect(sidebarModule).not.toBeNull();
    expect(scrollArea).not.toBeNull();

    let anchorTop = 140;
    const rect = (left: number, top: number, width: number, height: number) =>
      ({
        x: left,
        y: top,
        left,
        top,
        width,
        height,
        right: left + width,
        bottom: top + height,
        toJSON: () => ({}),
      }) as DOMRect;
    const moduleRect = rect(200, 80, 124, 600);
    const scrollAreaRect = rect(200, 100, 124, 500);
    vi.spyOn(cameraButton, "getBoundingClientRect").mockImplementation(() =>
      rect(220, anchorTop, 50, 28),
    );
    vi.spyOn(sidebarModule!, "getBoundingClientRect").mockReturnValue(moduleRect);
    vi.spyOn(scrollArea!, "getBoundingClientRect").mockReturnValue(scrollAreaRect);

    await user.click(cameraButton);
    const region = await screen.findByRole("region", { name: "相机选项" });
    await waitFor(() => expect(region.style.left).not.toBe(""));
    const drawerLeft = Number.parseFloat(region.style.left);
    expect(region).toHaveAttribute("data-placement", "right");
    expect(drawerLeft).toBeGreaterThan(moduleRect.right);
    expect(drawerLeft + Number.parseFloat(region.style.width)).toBeLessThanOrEqual(
      window.innerWidth,
    );
    expect(Number.parseFloat(region.style.top)).toBeGreaterThanOrEqual(scrollAreaRect.top);

    anchorTop = 60;
    fireEvent.scroll(scrollArea!);
    expect(screen.queryByRole("region", { name: "相机选项" })).not.toBeInTheDocument();
  });
});
