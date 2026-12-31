import { fireEvent, render, screen, within } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";

import { DEFAULT_APP_SETTINGS } from "../settings";
import type { GpuCapabilities } from "../types";
import { SettingsDialog } from "./SettingsDialog";

describe("SettingsDialog shortcuts and display", () => {
  it("offers an opt-in for automatic advance after marking", () => {
    const change = vi.fn();
    render(
      <SettingsDialog
        settings={DEFAULT_APP_SETTINGS}
        gpuCapabilities={null}
        themeMode="dark"
        onChange={change}
        onThemeChange={vi.fn()}
        onReset={vi.fn()}
        onClose={vi.fn()}
      />,
    );
    const toggle = screen.getByRole("checkbox", { name: "标记后自动前进" });
    expect(toggle).not.toBeChecked();
    fireEvent.click(toggle);
    expect(change).toHaveBeenCalledWith(expect.objectContaining({ autoAdvanceAfterMark: true }));
  });
  it("warns about conflicts, accepts clearing and normalizes new bindings", () => {
    function Dialog() {
      const [settings, setSettings] = useState(DEFAULT_APP_SETTINGS);
      return (
        <SettingsDialog
          settings={settings}
          gpuCapabilities={null}
          themeMode="dark"
          onChange={setSettings}
          onThemeChange={vi.fn()}
          onReset={vi.fn()}
          onClose={vi.fn()}
        />
      );
    }
    render(<Dialog />);
    fireEvent.click(screen.getByRole("tab", { name: /快捷键/ }));
    const purple = screen.getByRole("textbox", { name: "紫色快捷键" });
    fireEvent.change(purple, { target: { value: "F" } });
    expect(screen.getByRole("alert")).toHaveTextContent("单图预览");
    expect(purple).toHaveValue("");
    fireEvent.change(purple, { target: { value: "P" } });
    expect(purple).toHaveValue("p");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    fireEvent.change(purple, { target: { value: "" } });
    expect(purple).toHaveValue("");
  });

  it("explains startup column behavior and offers immediate application", () => {
    const apply = vi.fn();
    const change = vi.fn();
    render(
      <SettingsDialog
        settings={DEFAULT_APP_SETTINGS}
        gpuCapabilities={null}
        themeMode="dark"
        onChange={change}
        onThemeChange={vi.fn()}
        onReset={vi.fn()}
        onClose={vi.fn()}
        onApplyGridColumns={apply}
      />,
    );
    expect(screen.getByText(/下次启动时生效，也可立即应用/)).toBeInTheDocument();
    fireEvent.change(screen.getByRole("combobox", { name: "默认每行图片数" }), {
      target: { value: "8" },
    });
    expect(change).toHaveBeenCalledWith(expect.objectContaining({ defaultGridColumns: 8 }));
    fireEvent.click(screen.getByRole("button", { name: "立即应用" }));
    expect(apply).toHaveBeenCalledOnce();
  });
});

describe("SettingsDialog keyboard focus management", () => {
  it("focuses the dialog, traps Tab in both directions, and restores the trigger focus", async () => {
    const onClose = vi.fn();
    render(<button type="button">打开设置</button>);
    const trigger = screen.getByRole("button", { name: "打开设置" });
    trigger.focus();

    const dialogView = render(
      <SettingsDialog
        settings={DEFAULT_APP_SETTINGS}
        gpuCapabilities={null}
        themeMode="dark"
        onChange={vi.fn()}
        onThemeChange={vi.fn()}
        onReset={vi.fn()}
        onClose={onClose}
      />,
    );
    const dialog = screen.getByRole("dialog", { name: "设置" });
    await vi.waitFor(() =>
      expect(within(dialog).getByRole("radio", { name: "深色" })).toHaveFocus(),
    );

    const focusable = Array.from(
      dialog.querySelectorAll<HTMLElement>(
        'button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])',
      ),
    );
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    expect(first).toHaveAccessibleName("关闭设置");
    expect(last).toHaveAccessibleName("完成");

    last.focus();
    const forwardTab = new KeyboardEvent("keydown", {
      bubbles: true,
      cancelable: true,
      key: "Tab",
    });
    last.dispatchEvent(forwardTab);
    expect(forwardTab.defaultPrevented).toBe(true);
    expect(first).toHaveFocus();

    first.focus();
    const backwardTab = new KeyboardEvent("keydown", {
      bubbles: true,
      cancelable: true,
      key: "Tab",
      shiftKey: true,
    });
    first.dispatchEvent(backwardTab);
    expect(backwardTab.defaultPrevented).toBe(true);
    expect(last).toHaveFocus();

    const escape = new KeyboardEvent("keydown", {
      bubbles: true,
      cancelable: true,
      key: "Escape",
    });
    dialog.dispatchEvent(escape);
    expect(escape.defaultPrevented).toBe(true);
    expect(onClose).toHaveBeenCalledTimes(1);

    dialogView.unmount();
    expect(trigger).toHaveFocus();
  });
});

describe("SettingsDialog analysis batch capacity", () => {
  const readyCapabilities = (ceiling: number): GpuCapabilities => ({
    status: "hardware_detected",
    message: "DirectML 已就绪",
    adapters: [],
    selectedAdapterIndex: 0,
    dedicatedGpuAvailable: true,
    directml: { id: "directml", state: "ready", message: "ready" },
    recommendedAnalysisBatchSize: 16,
    highCapacityBatchCeiling: ceiling,
    adapterMemory: {
      budgetBytes: 8 * 1024 ** 3,
      currentUsageBytes: 2 * 1024 ** 3,
      availableBytes: 6 * 1024 ** 3,
    },
  });

  function renderDialog(
    analysisBatchSize: number,
    gpuCapabilities: GpuCapabilities,
    gpuAccelerationEnabled = true,
  ) {
    render(
      <SettingsDialog
        settings={{ ...DEFAULT_APP_SETTINGS, analysisBatchSize, gpuAccelerationEnabled }}
        gpuCapabilities={gpuCapabilities}
        themeMode="dark"
        onChange={vi.fn()}
        onThemeChange={vi.fn()}
        onReset={vi.fn()}
        onClose={vi.fn()}
      />,
    );
    fireEvent.click(screen.getByRole("tab", { name: /处理/ }));
  }

  it("offers every power-of-two tier from 1 to 128", () => {
    renderDialog(32, readyCapabilities(128));

    const batchSelect = screen.getByRole("combobox", { name: "分析批大小" });
    expect(batchSelect).toHaveValue("32");
    for (const tier of ["1", "2", "4（推荐）", "8", "16", "32", "64", "128"]) {
      expect(within(batchSelect).getByRole("option", { name: tier })).toBeEnabled();
    }
    expect(screen.getByText(/实际运行 32 张/)).toBeInTheDocument();
  });

  it("annotates targets above the budget instead of disabling them", () => {
    renderDialog(128, readyCapabilities(67));

    expect(screen.getByText(/可用显存 6\.0 GiB/)).toBeInTheDocument();
    const batchSelect = screen.getByRole("combobox", { name: "分析批大小" });
    expect(batchSelect).toHaveValue("128");
    expect(within(batchSelect).getByRole("option", { name: "128（自动降为 64）" })).toBeEnabled();
    expect(screen.getAllByText(/自动降为 64/).length).toBeGreaterThan(0);
  });

  it("shows the CPU cap without disabling the saved target", () => {
    renderDialog(128, readyCapabilities(128), false);

    const batchSelect = screen.getByRole("combobox", { name: "分析批大小" });
    expect(batchSelect).toHaveValue("128");
    expect(within(batchSelect).getByRole("option", { name: "128（自动降为 8）" })).toBeEnabled();
    expect(screen.getByText(/实际运行 8 张/)).toBeInTheDocument();
  });
});
