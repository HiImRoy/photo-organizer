import { type ComponentProps } from "react";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { emptyAssetFilter } from "../types";
import type { AssetListItem, SimilarAsset, SimilarAssetSearchResponse } from "../types";

const api = vi.hoisted(() => ({
  fetchSimilarAssetSearch: vi.fn(),
  fetchSimilarityClusters: vi.fn(),
  fetchThumbnail: vi.fn(),
}));

vi.mock("../api", () => api);

import { WorkflowWorkspace } from "./WorkflowWorkspace";

const referenceAsset = {
  id: 41,
  libraryId: 7,
  fileName: "参考照片.jpg",
  fileSize: 1200,
  width: 1200,
  height: 800,
} as AssetListItem;

const resultAsset: SimilarAsset = {
  id: 42,
  libraryId: 7,
  fileName: "结果照片.jpg",
  extension: "jpg",
  fileSize: 900,
  width: 900,
  height: 600,
  captureTime: null,
  rating: 0,
  colorLabel: null,
  isFavorite: false,
  thumbnailAvailable: true,
  similarity: 0.94,
};

const query = {
  version: 1 as const,
  libraryId: 7,
  filter: { ...emptyAssetFilter },
  sort: "file_name" as const,
  direction: "asc" as const,
  page: 1,
  pageSize: 120,
};

type WorkspaceProps = ComponentProps<typeof WorkflowWorkspace>;

const workspaceProps: WorkspaceProps = {
  libraryId: 7,
  selectedAssetIds: [],
  activeAsset: referenceAsset,
  scope: { kind: "query", query },
  scopeDescription: {
    kind: "query",
    label: "当前查询",
    count: 4,
    isExplicitSelection: false,
  },
  onSelectAsset: vi.fn(),
  onToggleSelection: vi.fn(),
  onUpdateRating: vi.fn(),
  onUpdateColorLabel: vi.fn(),
  onOpenAsset: vi.fn(),
  onBack: vi.fn(),
  onFavoriteChange: vi.fn(),
  initialTool: "similar",
  embedded: true,
};

function makeResponse(
  dimension: SimilarAssetSearchResponse["dimension"] = "color",
  items: SimilarAsset[] = [resultAsset],
  counts = { candidateCount: 1, omittedCount: 0, truncated: false },
): SimilarAssetSearchResponse {
  return { dimension, items, ...counts };
}

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((nextResolve, nextReject) => {
    resolve = nextResolve;
    reject = nextReject;
  });
  return { promise, resolve, reject };
}

describe("WorkflowWorkspace similarity search", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    api.fetchSimilarAssetSearch.mockImplementation((_libraryId, _assetId, dimension) =>
      Promise.resolve(makeResponse(dimension)),
    );
    api.fetchThumbnail.mockResolvedValue("data:image/jpeg;base64,preview");
    api.fetchSimilarityClusters.mockResolvedValue({
      clusters: [],
      embeddedAssetCount: 0,
      candidatePairCount: 0,
      truncated: false,
    });
  });

  it("searches by color on entry, switches dimension automatically, and keeps the reference fixed", async () => {
    const user = userEvent.setup();
    const onSelectAsset = vi.fn();
    render(<WorkflowWorkspace {...workspaceProps} onSelectAsset={onSelectAsset} />);

    expect(
      await screen.findByRole("button", { name: "结果照片.jpg 颜色分 0.94" }),
    ).toBeInTheDocument();
    expect(screen.getByText("0.94 分")).toBeInTheDocument();
    expect(api.fetchSimilarAssetSearch).toHaveBeenCalledWith(7, referenceAsset.id, "color");

    await user.click(screen.getByRole("button", { name: "内容" }));
    expect(
      await screen.findByRole("button", { name: "结果照片.jpg 内容分 0.94" }),
    ).toBeInTheDocument();
    expect(api.fetchSimilarAssetSearch).toHaveBeenLastCalledWith(7, referenceAsset.id, "content");

    await user.click(screen.getByRole("button", { name: "结果照片.jpg 内容分 0.94" }));
    expect(onSelectAsset).toHaveBeenCalledWith(resultAsset.id);

    expect(screen.getByText("参考照片")).toBeInTheDocument();
    expect(screen.getByText(referenceAsset.fileName)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "用当前图片作参考" }));
    await waitFor(() =>
      expect(api.fetchSimilarAssetSearch).toHaveBeenLastCalledWith(7, resultAsset.id, "content"),
    );
    expect(screen.getAllByText(resultAsset.fileName).length).toBeGreaterThan(0);
  });

  it("labels color results as ranked scores and reports the returned count", async () => {
    const secondResult: SimilarAsset = {
      ...resultAsset,
      id: 43,
      fileName: "第二张结果.jpg",
      similarity: 0.91,
    };
    api.fetchSimilarAssetSearch.mockResolvedValue(
      makeResponse("color", [resultAsset, secondResult], {
        candidateCount: 135,
        omittedCount: 3,
        truncated: true,
      }),
    );
    render(<WorkflowWorkspace {...workspaceProps} />);

    expect(
      await screen.findByRole("button", { name: "结果照片.jpg 颜色分 0.94" }),
    ).toBeInTheDocument();
    expect(screen.getByText("0.94 分")).toBeInTheDocument();
    expect(screen.getByText("0.91 分")).toBeInTheDocument();
    expect(
      screen.getByText(
        "按颜色接近程度排序 · 显示 2 张 · 当前图库候选 135 张 · 跳过 3 张缺少有效特征",
      ),
    ).toBeInTheDocument();
    expect(screen.queryByText(/显示前 80 张/)).not.toBeInTheDocument();
  });

  it("ignores a late response and error from the previous dimension", async () => {
    const user = userEvent.setup();
    const colorRequest = deferred<SimilarAssetSearchResponse>();
    const contentRequest = deferred<SimilarAssetSearchResponse>();
    api.fetchSimilarAssetSearch.mockImplementation((_libraryId, _assetId, dimension) =>
      dimension === "color" ? colorRequest.promise : contentRequest.promise,
    );
    render(<WorkflowWorkspace {...workspaceProps} />);

    expect(screen.getByRole("status")).toHaveTextContent("正在查找");
    await user.click(screen.getByRole("button", { name: "内容" }));
    expect(api.fetchSimilarAssetSearch).toHaveBeenLastCalledWith(7, referenceAsset.id, "content");

    contentRequest.resolve(makeResponse("content"));
    expect(
      await screen.findByRole("button", { name: "结果照片.jpg 内容分 0.94" }),
    ).toBeInTheDocument();
    colorRequest.reject(new Error("旧颜色请求失败"));

    await waitFor(() => expect(screen.queryByRole("alert")).not.toBeInTheDocument());
    expect(screen.getByRole("button", { name: "结果照片.jpg 内容分 0.94" })).toBeInTheDocument();
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });

  it("explains missing cached features without triggering analysis", async () => {
    api.fetchSimilarAssetSearch.mockResolvedValue(
      makeResponse("color", [], {
        candidateCount: 5,
        omittedCount: 5,
        truncated: false,
      }),
    );
    render(<WorkflowWorkspace {...workspaceProps} />);

    expect(await screen.findByText("先完成颜色分析")).toBeInTheDocument();
    expect(screen.getByText("当前图库中有 5 张候选，但没有可用的颜色特征。")).toBeInTheDocument();
    expect(api.fetchSimilarAssetSearch).toHaveBeenCalledTimes(1);
  });

  it("explains strict color rejection without asking for another analysis", async () => {
    api.fetchSimilarAssetSearch.mockResolvedValue(
      makeResponse("color", [], {
        candidateCount: 3,
        omittedCount: 0,
        truncated: false,
      }),
    );
    render(<WorkflowWorkspace {...workspaceProps} />);

    expect(await screen.findByText("没有颜色足够接近的照片")).toBeInTheDocument();
    expect(
      screen.getByText("当前图库中有 3 张候选具备有效颜色特征，但没有照片通过严格颜色匹配。"),
    ).toBeInTheDocument();
    expect(screen.queryByText("先完成颜色分析")).not.toBeInTheDocument();
    expect(api.fetchSimilarAssetSearch).toHaveBeenCalledTimes(1);
  });
});
