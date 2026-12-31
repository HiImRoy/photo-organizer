import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

const api = vi.hoisted(() => ({
  isDesktopRuntime: vi.fn(() => false),
  chooseOrganizationTargetFolder: vi.fn(),
  grantOrganizationTargetParent: vi.fn(),
  createOrganizationPlanV2: vi.fn(),
  readOrganizationPlanV2: vi.fn(),
  listRecentOrganizationPlansV2: vi.fn(),
  listCopyExportNamePresets: vi.fn(),
  previewCopyExportNames: vi.fn(),
  saveCopyExportNamePresets: vi.fn(),
}));

vi.mock("../api", () => api);

import { CopyExportWorkspace } from "./CopyExportWorkspace";
import { assetQueryFromV1, createAssetQueryV1 } from "../query";
import type {
  CopyExportRules,
  CopyPlanIssue,
  OrganizationPlanItemV2,
  OrganizationPlanSummaryV2,
  OrganizationPlanV2,
  OrganizationPlanScopeV2,
  RecentOrganizationPlanV2,
} from "../types";

const query = assetQueryFromV1(createAssetQueryV1(null));
const queryScope: OrganizationPlanScopeV2 = { kind: "query", query };
const rules: CopyExportRules = {
  version: "copy-export-rules-v2",
  layout: "preserve_original",
  conflictPolicy: "block",
  missingCaptureTimePolicy: "filename_then_unknown_folder",
  markUnknownTimeInFlat: true,
  fileName: {
    enabled: false,
    segments: ["capture_date", "capture_time", "original_stem"],
    dateFormat: "yyyy-MM-dd",
    timeFormat: "HH-mm-ss",
    separator: "_",
    prefix: "",
    suffix: "",
    invalidCharPolicy: "block",
  },
};

const summary: OrganizationPlanSummaryV2 = {
  planId: "plan-42",
  revision: "rev-1",
  status: "ready",
  scope: queryScope,
  targetRoot: "D:/导出/整理结果",
  matchedCount: 101,
  eligibleCount: 99,
  skippedCount: 1,
  blockedCount: 1,
  estimatedBytes: 4096,
  issues: [],
  snapshotBlake3: "snapshot-hash",
  createdAt: "2026-10-19T02:00:00Z",
  rules,
  filenameTimeCount: 0,
  modifiedTimeCount: 0,
  unknownTimeCount: 0,
  tree: {
    name: "整理结果",
    relativePath: "",
    fileCount: 99,
    byteCount: 4096,
    children: [
      {
        name: "海边",
        relativePath: "海边",
        fileCount: 4,
        byteCount: 2048,
        children: [],
      },
      {
        name: "巴塞罗那海岸线与现代建筑_晨间光影长目录名称校验",
        relativePath: "巴塞罗那海岸线与现代建筑_晨间光影长目录名称校验",
        fileCount: 3,
        byteCount: 1024,
        children: [
          {
            name: "交付版本 02 – café 与 финальная подборка",
            relativePath:
              "巴塞罗那海岸线与现代建筑_晨间光影长目录名称校验/交付版本 02 – café 与 финальная подборка",
            fileCount: 2,
            byteCount: 512,
            children: [],
          },
        ],
      },
    ],
  },
};

const item: OrganizationPlanItemV2 = {
  ordinal: 1,
  assetId: 12,
  libraryId: 7,
  sourceRootPath: "C:/图库",
  sourcePath: "C:/图库/海边/晚霞.png",
  sourceRelativePath: "海边/晚霞.png",
  sourceFingerprintBlake3: "source-hash",
  sourceSize: 4096,
  sourceModifiedAt: 1_760_000_000,
  captureTime: "2026-08-05T18:30:00",
  classificationRevision: 3,
  targetRelativePath: "海边/晚霞.png",
  targetPath: "D:/导出/整理结果/海边/晚霞.png",
  status: "ready",
  issues: [],
  timeSource: "exif",
  effectiveTime: "2026-08-05T18:30:00",
  targetFileName: "晚霞.png",
  cameraModel: null,
  lensModel: null,
  rating: null,
  category: null,
};

const planPage = (itemPage: number): OrganizationPlanV2 => ({
  summary,
  items: itemPage === 1 ? [item] : [{ ...item, ordinal: 101, assetId: 13 }],
  itemTotal: 101,
  itemPage,
  itemPageSize: 100,
});

beforeEach(() => {
  vi.clearAllMocks();
  api.chooseOrganizationTargetFolder.mockResolvedValue("D:/导出");
  api.grantOrganizationTargetParent.mockResolvedValue({
    grantId: "grant-1",
    displayPath: "D:/导出",
  });
  api.listCopyExportNamePresets.mockResolvedValue([]);
  api.saveCopyExportNamePresets.mockImplementation((presets: unknown) => Promise.resolve(presets));
  api.createOrganizationPlanV2.mockResolvedValue(summary);
  api.readOrganizationPlanV2.mockImplementation((_planId: string, page: number) =>
    Promise.resolve(planPage(page)),
  );
  api.listRecentOrganizationPlansV2.mockResolvedValue([
    {
      planId: summary.planId,
      revision: summary.revision,
      status: summary.status,
      targetRoot: summary.targetRoot,
      matchedCount: summary.matchedCount,
      eligibleCount: summary.eligibleCount,
      blockedCount: summary.blockedCount,
      createdAt: summary.createdAt,
    } satisfies RecentOrganizationPlanV2,
  ]);
});

describe("CopyExportWorkspace", () => {
  it("keeps an empty visible selection from exporting the entire query", async () => {
    const user = userEvent.setup();
    render(
      <CopyExportWorkspace
        query={query}
        selectedAssetIds={[]}
        hasSelection
        matchedCount={250}
        planIpcReady
        onClose={vi.fn()}
      />,
    );
    await user.click(screen.getByRole("button", { name: "选择" }));
    await waitFor(() => expect(api.grantOrganizationTargetParent).toHaveBeenCalled());
    expect(screen.getByRole("radio", { name: /只复制已选图片/ })).toBeChecked();
    expect(screen.getByRole("button", { name: "生成预览" })).toBeDisabled();
    expect(api.createOrganizationPlanV2).not.toHaveBeenCalled();
  });

  it("creates and pages a durable full-query preview with frozen path mappings", async () => {
    const user = userEvent.setup();
    render(
      <CopyExportWorkspace
        query={query}
        selectedAssetIds={[12]}
        matchedCount={250}
        planIpcReady
        onClose={vi.fn()}
      />,
    );

    await user.click(screen.getByRole("radio", { name: /当前全部匹配/ }));
    await user.click(screen.getByRole("button", { name: "选择" }));
    await waitFor(() => expect(api.grantOrganizationTargetParent).toHaveBeenCalledWith("D:/导出"));

    expect(screen.getByRole("heading", { name: "导出预览" })).toBeInTheDocument();
    await waitFor(() =>
      expect(screen.getByLabelText("新目录放在")).toHaveAttribute("title", "D:/导出"),
    );
    expect(document.querySelector(".copy-export-footer-destination")).toHaveTextContent(
      "D:/导出/整理结果",
    );
    expect(screen.queryByText(/原文件保持不变/)).not.toBeInTheDocument();
    expect(document.querySelector(".copy-export-workspace .safety-dot")).toBeNull();

    await user.clear(screen.getByLabelText("新目录名称"));
    await user.type(screen.getByLabelText("新目录名称"), "旅途");
    await user.click(screen.getByRole("button", { name: "生成预览" }));

    await screen.findByText("第 1 / 2 页 · 共 101 项");
    expect(screen.getByText("D:/导出/整理结果")).toBeInTheDocument();
    const footer = document.querySelector(".copy-export-footer");
    expect(footer).toContainElement(screen.getByRole("button", { name: "返回图库" }));
    expect(footer).toContainElement(screen.getByRole("button", { name: "重新生成预览" }));
    expect(footer).toContainElement(screen.getByRole("button", { name: "复制…" }));
    const jobPanel = document.querySelector(".organization-job-panel");
    const mappingHeading = document.querySelector(".organization-mapping-heading");
    expect(jobPanel?.compareDocumentPosition(mappingHeading!)).toBe(
      Node.DOCUMENT_POSITION_FOLLOWING,
    );
    expect(api.createOrganizationPlanV2).toHaveBeenCalledWith({
      scope: { kind: "query", query },
      target: { parentGrantId: "grant-1", childName: "旅途" },
      rules,
    });
    expect(api.readOrganizationPlanV2).toHaveBeenCalledWith("plan-42", 1, 100);
    const rows = screen.getAllByRole("row");
    expect(rows).toHaveLength(2);
    expect(within(rows[0]!).getByRole("columnheader", { name: "文件名" })).toBeInTheDocument();
    expect(
      within(rows[0]!).getByRole("columnheader", { name: "预期保存路径" }),
    ).toBeInTheDocument();
    expect(within(rows[0]!).getByRole("columnheader", { name: "大小" })).toBeInTheDocument();
    expect(within(rows[1]!).getByRole("cell", { name: "晚霞.png" })).toBeInTheDocument();
    expect(within(rows[1]!).getByRole("cell", { name: "海边/晚霞.png" })).toBeInTheDocument();
    expect(within(rows[1]!).getByRole("cell", { name: "4.00 KB" })).toBeInTheDocument();
    expect(screen.queryByText("预计去向")).not.toBeInTheDocument();
    expect(screen.getAllByText("晚霞.png")).toHaveLength(1);
    expect(screen.queryByText("D:/导出/整理结果/海边/晚霞.png")).not.toBeInTheDocument();
    expect(document.querySelector(".organization-detail")).toBeNull();
    expect(document.querySelector(".copy-export-tree")).toBeNull();
    expect(document.querySelector(".copy-export-summary")).toBeNull();
    expect(screen.queryByLabelText("冻结的预览设置")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "下一页" }));
    await waitFor(() =>
      expect(api.readOrganizationPlanV2).toHaveBeenLastCalledWith("plan-42", 2, 100),
    );
    expect(screen.getByText("第 2 / 2 页 · 共 101 项")).toBeInTheDocument();

    await user.selectOptions(screen.getByLabelText("目录布局"), "capture_year_month");
    expect(screen.queryByText("第 2 / 2 页 · 共 101 项")).not.toBeInTheDocument();
    expect(screen.getByText(/设置已更改；旧预览已清除/)).toBeInTheDocument();
  });

  it("restores and displays the frozen settings from a saved plan", async () => {
    const user = userEvent.setup();
    const historicalSummary = {
      ...summary,
      rules: { ...rules, layout: "capture_year_month" as const },
    };
    api.readOrganizationPlanV2.mockResolvedValueOnce({
      ...planPage(1),
      summary: historicalSummary,
    });
    render(
      <CopyExportWorkspace
        query={query}
        selectedAssetIds={[]}
        matchedCount={3}
        planIpcReady
        onClose={vi.fn()}
      />,
    );

    await user.click(screen.getByText("恢复已保存的预览", { selector: "summary" }));
    const recentPlanOption = await screen.findByRole("option", {
      name: /整理结果.*101 张/,
    });
    expect(recentPlanOption).toHaveAttribute("title", "D:/导出/整理结果");
    await user.selectOptions(screen.getByLabelText("恢复已保存的预览"), "plan-42");
    await screen.findByText("第 1 / 2 页 · 共 101 项");
    expect(screen.getByLabelText("目录布局")).toHaveValue("capture_year_month");
  });

  it("shows an existing target as a readable reason on each blocked file row", async () => {
    const user = userEvent.setup();
    const targetIssue: CopyPlanIssue = {
      code: "target_exists",
      detail: "目标文件夹已存在；复制计划只允许创建全新的目录。",
      assetId: null,
      sourcePath: null,
      targetPath: summary.targetRoot,
    };
    const blockedSummary: OrganizationPlanSummaryV2 = {
      ...summary,
      status: "blocked",
      eligibleCount: 0,
      blockedCount: 1,
      issues: [targetIssue],
    };
    api.createOrganizationPlanV2.mockResolvedValueOnce(blockedSummary);
    api.readOrganizationPlanV2.mockResolvedValueOnce({
      ...planPage(1),
      summary: blockedSummary,
      items: [{ ...item, status: "blocked", issues: [targetIssue] }],
      itemTotal: 1,
    });
    render(
      <CopyExportWorkspace
        query={query}
        selectedAssetIds={[]}
        matchedCount={1}
        planIpcReady
        onClose={vi.fn()}
      />,
    );

    expect(document.querySelector(".copy-export-empty-state")).toHaveTextContent(
      "设置范围和去向后生成预览",
    );
    expect(document.querySelector(".copy-export-target-path")).toBeNull();
    await user.click(screen.getByRole("button", { name: "选择" }));
    await waitFor(() => expect(api.grantOrganizationTargetParent).toHaveBeenCalled());
    await user.click(screen.getByRole("button", { name: "生成预览" }));

    expect(
      await screen.findByText("无法复制：目标文件夹已存在；复制计划只允许创建全新的目录。"),
    ).toBeInTheDocument();
    expect(screen.getByText("当前预览有 1 项无法复制")).toBeInTheDocument();
    expect(screen.queryByText("target_exists")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "复制…" })).toBeDisabled();
  });

  it("clears a query-scoped preview when the active filter changes", async () => {
    const user = userEvent.setup();
    const props = {
      query,
      selectedAssetIds: [12],
      matchedCount: 3,
      planIpcReady: true,
      onClose: vi.fn(),
    };
    const view = render(<CopyExportWorkspace {...props} />);

    await user.click(screen.getByRole("radio", { name: /当前全部匹配/ }));
    await user.click(screen.getByRole("button", { name: "选择" }));
    await user.click(screen.getByRole("button", { name: "生成预览" }));
    await screen.findByText("第 1 / 2 页 · 共 101 项");

    view.rerender(
      <CopyExportWorkspace
        {...props}
        query={{ ...query, filter: { ...query.filter, ratings: [4] } }}
      />,
    );

    expect(await screen.findByText(/当前筛选已变化；旧预览已清除/)).toBeInTheDocument();
    expect(screen.queryByText("第 1 / 2 页 · 共 101 项")).not.toBeInTheDocument();
  });

  it("switches to appending a sequence number when the layout becomes flat", async () => {
    const user = userEvent.setup();
    render(
      <CopyExportWorkspace
        query={query}
        selectedAssetIds={[]}
        matchedCount={3}
        planIpcReady
        onClose={vi.fn()}
      />,
    );

    await user.click(screen.getByText("高级规则", { selector: "summary" }));
    expect(screen.getByLabelText("同名文件")).toHaveValue("block");
    await user.selectOptions(screen.getByLabelText("目录布局"), "flat");

    expect(screen.getByLabelText("同名文件")).toHaveValue("sequence");
    expect(screen.getByText(/平铺会把所有文件放在同一层/)).toBeInTheDocument();
    expect(screen.getByLabelText(/给时间未知的文件加/)).toBeChecked();
    await user.click(screen.getByLabelText(/给时间未知的文件加/));
    expect(screen.getByLabelText(/给时间未知的文件加/)).not.toBeChecked();
  });

  it("labels the time source of rows that have no EXIF capture time", async () => {
    const user = userEvent.setup();
    api.createOrganizationPlanV2.mockResolvedValueOnce({
      ...summary,
      filenameTimeCount: 1,
      unknownTimeCount: 1,
    });
    api.readOrganizationPlanV2.mockResolvedValueOnce({
      ...planPage(1),
      summary: { ...summary, filenameTimeCount: 1, unknownTimeCount: 1 },
      items: [
        {
          ...item,
          ordinal: 1,
          assetId: 12,
          timeSource: "filename" as const,
          effectiveTime: "2026-01-24T23:43:35",
          targetFileName: "未知时间_mmexport1769269415044.jpg",
          targetRelativePath: "未知时间_mmexport1769269415044.jpg",
        },
        {
          ...item,
          ordinal: 2,
          assetId: 13,
          timeSource: "unknown" as const,
          effectiveTime: null,
          targetFileName: "未知时间_IMG_002.jpg",
          targetRelativePath: "未知时间_IMG_002.jpg",
        },
      ],
      itemTotal: 2,
    });
    render(
      <CopyExportWorkspace
        query={query}
        selectedAssetIds={[]}
        matchedCount={2}
        planIpcReady
        onClose={vi.fn()}
      />,
    );

    await user.click(screen.getByRole("button", { name: "选择" }));
    await user.click(screen.getByRole("button", { name: "生成预览" }));

    expect(await screen.findByText("文件名时间（推测）")).toBeInTheDocument();
    expect(screen.getByText("时间未知")).toBeInTheDocument();
    expect(screen.getByText("1 张用文件名时间 · 1 张时间未知")).toBeInTheDocument();
  });

  it("builds file names from labeled segments without exposing variables", async () => {
    const user = userEvent.setup();
    api.previewCopyExportNames.mockResolvedValue([
      {
        sourceName: "mmexport1769269415044.jpg",
        targetName: "2026-01-24_23-43-35_mmexport1769269415044.jpg",
        timeSource: "filename" as const,
        effectiveTime: "2026-01-24T23:43:35",
        problem: null,
      },
    ]);
    render(
      <CopyExportWorkspace
        query={query}
        selectedAssetIds={[]}
        matchedCount={3}
        planIpcReady
        onClose={vi.fn()}
      />,
    );

    await user.click(screen.getByText("文件重命名", { selector: "summary" }));
    await user.click(screen.getByLabelText("按规则重命名文件"));

    // Segments are chosen by Chinese labels; no template variable is visible.
    expect(screen.getByText("拍摄日期")).toBeInTheDocument();
    expect(screen.queryByText(/\{[a-z_]+\}/)).not.toBeInTheDocument();
    expect(screen.getByLabelText("日期格式")).toHaveValue("yyyy-MM-dd");

    expect(
      await screen.findByText("2026-01-24_23-43-35_mmexport1769269415044.jpg"),
    ).toBeInTheDocument();

    await user.selectOptions(screen.getByLabelText("连接符"), "-");
    await waitFor(() =>
      expect(api.previewCopyExportNames).toHaveBeenLastCalledWith(
        { kind: "query", query },
        expect.objectContaining({
          fileName: expect.objectContaining({ enabled: true, separator: "-" }),
        }),
        3,
      ),
    );

    await user.type(screen.getByLabelText("新预设名称"), "微信导出");
    await user.click(screen.getByRole("button", { name: "保存预设" }));
    await waitFor(() =>
      expect(api.saveCopyExportNamePresets).toHaveBeenCalledWith([
        expect.objectContaining({
          name: "微信导出",
          fileName: expect.objectContaining({ enabled: true, separator: "-" }),
        }),
      ]),
    );
  });

  it("keeps plan creation unavailable in browser preview mode", async () => {
    const user = userEvent.setup();
    render(
      <CopyExportWorkspace
        query={query}
        selectedAssetIds={[]}
        matchedCount={3}
        onClose={vi.fn()}
      />,
    );

    await user.click(screen.getByRole("button", { name: "选择" }));
    expect(await screen.findAllByText(/整理预览仅在 PhotoOrganizer 桌面应用中可用/)).toHaveLength(
      2,
    );
    expect(screen.getByRole("button", { name: "生成预览" })).toBeDisabled();
    await user.click(screen.getByText("恢复已保存的预览", { selector: "summary" }));
    expect(screen.getByLabelText("已保存的复制任务")).toBeInTheDocument();
    await user.click(screen.getByText("任务记录"));
    expect(screen.getByLabelText("已保存的复制任务")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "复制…" })).toBeDisabled();
    expect(api.grantOrganizationTargetParent).not.toHaveBeenCalled();
    expect(api.createOrganizationPlanV2).not.toHaveBeenCalled();
    expect(api.readOrganizationPlanV2).not.toHaveBeenCalled();
  });
});
