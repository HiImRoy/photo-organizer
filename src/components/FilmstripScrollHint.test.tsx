import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { FilmstripScrollHint } from "./FilmstripScrollHint";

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

function buildHost({ scrollWidth = 1000, clientWidth = 400 } = {}) {
  const host = document.createElement("div");
  host.className = "filmstrip";
  Object.defineProperties(host, {
    clientWidth: { configurable: true, value: clientWidth },
    scrollWidth: { configurable: true, value: scrollWidth },
    scrollLeft: { configurable: true, writable: true, value: 0 },
  });
  host.getBoundingClientRect = () =>
    fakeRect({ top: 500, bottom: 616, left: 0, right: clientWidth });
  document.body.appendChild(host);
  return host;
}

const tiles = [
  { position: 2, label: "拍摄时间：2026/08/05" },
  { position: 3, label: "光圈：f/5.6" },
  { position: 4, label: "c.jpg" },
];

beforeEach(() => {
  vi.spyOn(window, "requestAnimationFrame").mockImplementation((callback) =>
    window.setTimeout(() => callback(0), 0),
  );
  vi.spyOn(window, "cancelAnimationFrame").mockImplementation((id) => window.clearTimeout(id));
});

afterEach(() => {
  cleanup();
  document.body.replaceChildren();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe("FilmstripScrollHint", () => {
  it("names the photo under the thumb and parks the bubble above it", async () => {
    const host = buildHost();
    const view = render(
      <FilmstripScrollHint
        scrollHostRef={{ current: host }}
        tiles={tiles}
        tilePitch={93}
        totalCount={10}
      />,
    );
    const hint = view.container.querySelector<HTMLElement>(".filmstrip-scroll-hint");
    expect(hint).not.toBeNull();
    if (!hint) throw new Error("hint missing");

    expect(hint.classList.contains("is-visible")).toBe(false);

    // Thumb centre lands on result index 3: scrollLeft 3 * 93.
    host.scrollLeft = 3 * 93;
    await act(async () => {
      host.dispatchEvent(new Event("scroll"));
      await new Promise((resolve) => window.setTimeout(resolve, 20));
    });

    expect(hint.classList.contains("is-visible")).toBe(true);
    expect(hint.textContent).toBe("光圈：f/5.6");

    // Bubble centres on the horizontal thumb: thumb width 400*400/1000 = 160,
    // travel 240, thumbLeft 279/600*240 = 111.6 -> centre 191.6.
    expect(Number.parseFloat(hint.style.left)).toBeCloseTo(191.6, 5);
    // Parked just above the filmstrip's top edge (container rect is 0-based).
    expect(hint.style.top).toBe("500px");
  });

  it("stays quiet while the thumb sits over a not-yet-loaded photo", async () => {
    const host = buildHost();
    const view = render(
      <FilmstripScrollHint
        scrollHostRef={{ current: host }}
        tiles={tiles}
        tilePitch={93}
        totalCount={10}
      />,
    );
    const hint = view.container.querySelector<HTMLElement>(".filmstrip-scroll-hint");
    if (!hint) throw new Error("hint missing");

    host.scrollLeft = 7 * 93;
    await act(async () => {
      host.dispatchEvent(new Event("scroll"));
      await new Promise((resolve) => window.setTimeout(resolve, 20));
    });

    expect(hint.textContent).toBe("");
    expect(hint.classList.contains("is-visible")).toBe(false);

    // The window landing behind the thumb fills the label in while the scrub
    // is still warm — the bubble appears without needing another scroll event.
    await act(async () => {
      view.rerender(
        <FilmstripScrollHint
          scrollHostRef={{ current: host }}
          tiles={[...tiles, { position: 7, label: "拍摄时间：2026/06/17" }]}
          tilePitch={93}
          totalCount={10}
        />,
      );
      await new Promise((resolve) => window.setTimeout(resolve, 20));
    });
    expect(hint.textContent).toBe("拍摄时间：2026/06/17");
    expect(hint.classList.contains("is-visible")).toBe(true);
  });

  it("keeps the windowed label when positions are not global", async () => {
    const host = buildHost();
    const view = render(
      <FilmstripScrollHint
        scrollHostRef={{ current: host }}
        tiles={tiles}
        tilePitch={93}
        totalCount={null}
      />,
    );
    const hint = view.container.querySelector<HTMLElement>(".filmstrip-scroll-hint");
    if (!hint) throw new Error("hint missing");

    // Windowed mode offsets by the first loaded tile's position (here 2).
    host.scrollLeft = 93;
    await act(async () => {
      host.dispatchEvent(new Event("scroll"));
      await new Promise((resolve) => window.setTimeout(resolve, 20));
    });

    expect(hint.textContent).toBe("光圈：f/5.6");
  });

  it("stays hidden when the filmstrip does not overflow", async () => {
    const host = buildHost({ scrollWidth: 400, clientWidth: 400 });
    const view = render(
      <FilmstripScrollHint
        scrollHostRef={{ current: host }}
        tiles={tiles}
        tilePitch={93}
        totalCount={10}
      />,
    );
    const hint = view.container.querySelector<HTMLElement>(".filmstrip-scroll-hint");
    if (!hint) throw new Error("hint missing");

    await act(async () => {
      host.dispatchEvent(new Event("scroll"));
      await new Promise((resolve) => window.setTimeout(resolve, 20));
    });

    expect(hint.classList.contains("is-visible")).toBe(false);
    expect(hint.textContent).toBe("");
  });

  it("stays silent while the strip is wheel-panned and retires a thumb bubble", async () => {
    const host = buildHost();
    const view = render(
      <FilmstripScrollHint
        scrollHostRef={{ current: host }}
        tiles={tiles}
        tilePitch={93}
        totalCount={10}
      />,
    );
    const hint = view.container.querySelector<HTMLElement>(".filmstrip-scroll-hint");
    if (!hint) throw new Error("hint missing");

    // Wheel panning moves the strip, it is not a scrub: no bubble.
    host.scrollLeft = 3 * 93;
    await act(async () => {
      host.dispatchEvent(new WheelEvent("wheel", { deltaY: 120 }));
      host.dispatchEvent(new Event("scroll"));
      await new Promise((resolve) => window.setTimeout(resolve, 20));
    });
    expect(hint.classList.contains("is-visible")).toBe(false);

    // A thumb drag shows it...
    await act(async () => {
      host.dispatchEvent(new MouseEvent("mousedown", { clientX: host.clientWidth + 2 }));
      host.dispatchEvent(new Event("scroll"));
      await new Promise((resolve) => window.setTimeout(resolve, 20));
    });
    expect(hint.classList.contains("is-visible")).toBe(true);

    // ...and a wheel taking over retires it instead of leaving stale info up.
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
    const view = render(
      <FilmstripScrollHint
        scrollHostRef={{ current: host }}
        tiles={tiles}
        tilePitch={93}
        totalCount={10}
      />,
    );
    const hint = view.container.querySelector<HTMLElement>(".filmstrip-scroll-hint");
    if (!hint) throw new Error("hint missing");

    host.scrollLeft = 3 * 93;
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
});
