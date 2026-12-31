import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { GridScrollHint } from "./GridScrollHint";

type RectInit = { top: number; bottom: number; left?: number; right?: number };

function fakeRect({ top, bottom, left = 0, right = 800 }: RectInit): DOMRect {
  return {
    top,
    bottom,
    left,
    right,
    width: right - left,
    height: bottom - top,
    x: left,
    y: top,
    toJSON: () => ({}),
  } as DOMRect;
}

function buildHost() {
  const host = document.createElement("div");
  host.className = "grid-workspace-results";
  Object.defineProperties(host, {
    clientHeight: { configurable: true, value: 400 },
    clientWidth: { configurable: true, value: 790 },
    offsetWidth: { configurable: true, value: 800 },
    scrollTop: { configurable: true, writable: true, value: 0 },
    scrollHeight: { configurable: true, value: 1600 },
  });
  host.getBoundingClientRect = () => fakeRect({ top: 0, bottom: 400 });

  // Card rects track scrollTop so the "first visible card" flips as the grid
  // scrolls, mirroring real layout behaviour in jsdom (which has none).
  for (const [index, label] of ["拍摄时间：2026/08/06", "光圈：f/5.6"].entries()) {
    const shell = document.createElement("div");
    shell.className = "asset-card-shell";
    const context = document.createElement("span");
    context.className = "asset-context-value";
    context.setAttribute("title", label);
    context.textContent = label.split("：")[1] ?? label;
    shell.appendChild(context);
    shell.getBoundingClientRect = () =>
      fakeRect({
        top: 10 + index * 220 - host.scrollTop,
        bottom: 200 + index * 220 - host.scrollTop,
      });
    host.appendChild(shell);
  }
  document.body.appendChild(host);
  return host;
}

beforeEach(() => {
  vi.spyOn(window, "requestAnimationFrame").mockImplementation((callback) =>
    window.setTimeout(() => callback(0), 0),
  );
  vi.spyOn(window, "cancelAnimationFrame").mockImplementation((id) => window.clearTimeout(id));
});

afterEach(() => {
  cleanup();
  document.body.replaceChildren();
  // Real timers first: the fake-timers install can swallow the rAF shim and
  // leave `window.requestAnimationFrame` undefined for the next spy setup.
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("GridScrollHint", () => {
  it("shows the first visible thumbnail's sort context beside the scrollbar while scrolling", async () => {
    const host = buildHost();
    const view = render(<GridScrollHint scrollHostRef={{ current: host }} />);
    const hint = view.container.querySelector<HTMLElement>(".grid-scroll-hint");
    expect(hint).not.toBeNull();
    if (!hint) throw new Error("hint missing");

    expect(hint.classList.contains("is-visible")).toBe(false);

    await act(async () => {
      host.dispatchEvent(new Event("scroll"));
      await new Promise((resolve) => window.setTimeout(resolve, 20));
    });

    expect(hint.classList.contains("is-visible")).toBe(true);
    expect(hint.textContent).toBe("拍摄时间：2026/08/06");

    // Bubble parks at the scrollbar thumb's vertical centre: thumb height
    // 400*400/1600 = 100, travel 300, scrollTop 0 -> centre 50.
    expect(hint.style.top).toBe("50px");
    // Scrollbar gutter (offsetWidth - clientWidth) + 10px breathing room.
    expect(hint.style.right).toBe("20px");
  });

  it("mirrors the context of the card that is first in the viewport after scrolling", async () => {
    const host = buildHost();
    const view = render(<GridScrollHint scrollHostRef={{ current: host }} />);
    const hint = view.container.querySelector<HTMLElement>(".grid-scroll-hint");
    if (!hint) throw new Error("hint missing");

    host.scrollTop = 220;
    await act(async () => {
      host.dispatchEvent(new Event("scroll"));
      await new Promise((resolve) => window.setTimeout(resolve, 20));
    });

    expect(hint.textContent).toBe("光圈：f/5.6");
  });

  it("stays hidden when the grid does not overflow", async () => {
    const host = buildHost();
    Object.defineProperty(host, "scrollHeight", { configurable: true, value: 400 });
    const view = render(<GridScrollHint scrollHostRef={{ current: host }} />);
    const hint = view.container.querySelector<HTMLElement>(".grid-scroll-hint");
    if (!hint) throw new Error("hint missing");

    await act(async () => {
      host.dispatchEvent(new Event("scroll"));
      await new Promise((resolve) => window.setTimeout(resolve, 20));
    });

    expect(hint.classList.contains("is-visible")).toBe(false);
    expect(hint.textContent).toBe("");
  });

  it("stays silent while the grid is wheel-panned and retires a thumb bubble", async () => {
    const host = buildHost();
    const view = render(<GridScrollHint scrollHostRef={{ current: host }} />);
    const hint = view.container.querySelector<HTMLElement>(".grid-scroll-hint");
    if (!hint) throw new Error("hint missing");

    await act(async () => {
      host.dispatchEvent(new WheelEvent("wheel", { deltaY: 120 }));
      host.dispatchEvent(new Event("scroll"));
      await new Promise((resolve) => window.setTimeout(resolve, 20));
    });
    expect(hint.classList.contains("is-visible")).toBe(false);

    await act(async () => {
      host.dispatchEvent(new MouseEvent("mousedown", { clientX: host.clientWidth + 2 }));
      host.dispatchEvent(new Event("scroll"));
      await new Promise((resolve) => window.setTimeout(resolve, 20));
    });
    expect(hint.classList.contains("is-visible")).toBe(true);

    await act(async () => {
      host.dispatchEvent(new WheelEvent("wheel", { deltaY: 120 }));
      host.dispatchEvent(new Event("scroll"));
      await new Promise((resolve) => window.setTimeout(resolve, 20));
    });
    expect(hint.classList.contains("is-visible")).toBe(false);
  });

  it("hides again shortly after scrolling stops", async () => {
    vi.useFakeTimers();
    const host = buildHost();
    const view = render(<GridScrollHint scrollHostRef={{ current: host }} />);
    const hint = view.container.querySelector<HTMLElement>(".grid-scroll-hint");
    if (!hint) throw new Error("hint missing");

    await act(async () => {
      host.dispatchEvent(new Event("scroll"));
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(hint.classList.contains("is-visible")).toBe(true);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000);
    });
    expect(hint.classList.contains("is-visible")).toBe(false);
  });

  function appendLateRow(host: HTMLElement, title: string) {
    const shell = document.createElement("div");
    shell.className = "asset-card-shell";
    const context = document.createElement("span");
    context.className = "asset-context-value";
    context.setAttribute("title", title);
    shell.appendChild(context);
    shell.getBoundingClientRect = () => fakeRect({ top: 10, bottom: 200 });
    host.appendChild(shell);
  }

  it("fills the bubble in when virtual rows land after the scroll stopped", async () => {
    const host = buildHost();
    for (const shell of Array.from(host.querySelectorAll(".asset-card-shell"))) shell.remove();
    const view = render(<GridScrollHint scrollHostRef={{ current: host }} />);
    const hint = view.container.querySelector<HTMLElement>(".grid-scroll-hint");
    if (!hint) throw new Error("hint missing");

    // The scroll ends before the virtual grid swaps its rows in: nothing to
    // read yet, so the bubble waits instead of showing a stale label.
    await act(async () => {
      host.dispatchEvent(new Event("scroll"));
      await new Promise((resolve) => window.setTimeout(resolve, 20));
    });
    expect(hint.classList.contains("is-visible")).toBe(false);

    appendLateRow(host, "拍摄时间：2026/06/17");
    await act(async () => {
      await new Promise((resolve) => window.setTimeout(resolve, 400));
    });
    expect(hint.classList.contains("is-visible")).toBe(true);
    expect(hint.textContent).toBe("拍摄时间：2026/06/17");
  });

  it("keeps quiet for wheel panning even when rows land late", async () => {
    const host = buildHost();
    for (const shell of Array.from(host.querySelectorAll(".asset-card-shell"))) shell.remove();
    const view = render(<GridScrollHint scrollHostRef={{ current: host }} />);
    const hint = view.container.querySelector<HTMLElement>(".grid-scroll-hint");
    if (!hint) throw new Error("hint missing");

    await act(async () => {
      host.dispatchEvent(new WheelEvent("wheel", { deltaY: 120 }));
      host.dispatchEvent(new Event("scroll"));
      await new Promise((resolve) => window.setTimeout(resolve, 20));
    });

    appendLateRow(host, "拍摄时间：2026/06/17");
    await act(async () => {
      await new Promise((resolve) => window.setTimeout(resolve, 400));
    });
    expect(hint.classList.contains("is-visible")).toBe(false);
    expect(hint.textContent).toBe("");
  });
});
