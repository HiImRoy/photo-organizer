import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  chooseMaintenanceDirectory,
  executeLocalMaintenance,
  previewLocalBackup,
  previewLocalRestore,
} from "../backupApi";
import { LocalMaintenanceSettings } from "./LocalMaintenanceSettings";

vi.mock("../backupApi", () => ({
  chooseMaintenanceDirectory: vi.fn(),
  previewLocalBackup: vi.fn(),
  previewLocalRestore: vi.fn(),
  executeLocalMaintenance: vi.fn(),
}));

const backupPlan = {
  kind: "backup" as const,
  sourcePath: "C:\\数据",
  destinationPath: "D:\\备份\\新目录",
  fileCount: 12,
  estimatedBytes: 2048,
  authorizationToken: "test-token",
};
const restorePlan = {
  ...backupPlan,
  kind: "restore" as const,
  sourcePath: "D:\\备份",
  destinationPath: "E:\\恢复\\新目录",
};

beforeEach(() => {
  vi.resetAllMocks();
});

describe("local maintenance", () => {
  it("requires a preview and explicit confirmation before backup", async () => {
    const user = userEvent.setup();
    vi.mocked(chooseMaintenanceDirectory).mockResolvedValue("D:\\备份");
    vi.mocked(previewLocalBackup).mockResolvedValue(backupPlan);
    vi.mocked(executeLocalMaintenance).mockResolvedValue(undefined);
    render(<LocalMaintenanceSettings />);
    expect(screen.getByRole("button", { name: "预览备份" })).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "选择备份位置" }));
    await user.click(screen.getByRole("button", { name: "预览备份" }));
    expect(await screen.findByText(/12 个文件/)).toBeInTheDocument();
    expect(executeLocalMaintenance).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "确认备份" }));
    expect(executeLocalMaintenance).toHaveBeenCalledWith(backupPlan);
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("备份已完成"));
  });

  it("previews restoration to a separate parent and reports errors", async () => {
    const user = userEvent.setup();
    vi.mocked(chooseMaintenanceDirectory)
      .mockResolvedValueOnce("D:\\备份")
      .mockResolvedValueOnce("E:\\恢复");
    vi.mocked(previewLocalRestore).mockResolvedValue(restorePlan);
    vi.mocked(executeLocalMaintenance).mockRejectedValue(new Error("目录已存在"));
    render(<LocalMaintenanceSettings />);
    await user.click(screen.getByRole("button", { name: "恢复" }));
    await user.click(screen.getByRole("button", { name: "选择备份目录" }));
    await user.click(screen.getByRole("button", { name: "选择恢复位置" }));
    await user.click(screen.getByRole("button", { name: "预览恢复" }));
    expect(previewLocalRestore).toHaveBeenCalledWith("D:\\备份", "E:\\恢复");
    await user.click(await screen.findByRole("button", { name: "确认恢复" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("目录已存在");
    expect(screen.queryByRole("button", { name: "确认恢复" })).not.toBeInTheDocument();
  });
});
