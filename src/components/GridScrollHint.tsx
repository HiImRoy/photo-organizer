import { useEffect, useRef, type RefObject } from "react";

import "./gridScrollHint.css";

const HIDE_DELAY_MS = 900;

type GridScrollHintProps = {
  scrollHostRef: RefObject<HTMLDivElement | null>;
};

/**
 * Scroll-scrubber bubble shown to the left of the scrollbar while the gallery
 * scrollbar thumb is being dragged. It mirrors the sort/filter context line
 * drawn at the bottom-left of the first visible thumbnail — the value the
 * current ordering actually keys on, e.g. "拍摄时间：2026/08/06" or
 * "光圈：f/5.6" — so the thumb position is readable without squinting at cards.
 * Wheel scrolling is grid panning, not scrubbing, so it stays silent.
 *
 * Reads the rendered cards directly instead of the query cache so it works for
 * both the virtual grid and the grouped grid without touching render paths.
 */
export function GridScrollHint({ scrollHostRef }: GridScrollHintProps) {
  const hintRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const host = scrollHostRef.current;
    const hint = hintRef.current;
    if (!host || !hint) return undefined;

    let frame = 0;
    let hideTimer: number | null = null;
    let retryTimer: number | null = null;
    let retryBudget = 0;
    let lastWheelAt = Number.NEGATIVE_INFINITY;

    const hide = () => {
      hint.classList.remove("is-visible");
    };

    const update = () => {
      frame = 0;
      const hostRect = host.getBoundingClientRect();
      const overflow = host.scrollHeight - host.clientHeight;
      if (hostRect.height <= 0 || overflow <= 1) {
        hide();
        return;
      }

      // First thumbnail intersecting the viewport carries the context line the
      // bubble mirrors. Placeholders hold no card, so they are skipped.
      let label = "";
      for (const shell of host.querySelectorAll<HTMLElement>(".asset-card-shell")) {
        const rect = shell.getBoundingClientRect();
        if (rect.bottom <= hostRect.top + 1 || rect.top >= hostRect.bottom - 1) continue;
        const context = shell.querySelector<HTMLElement>(".asset-context-value");
        label =
          context?.getAttribute("title") ||
          context?.textContent?.trim() ||
          shell.querySelector<HTMLElement>(".asset-title")?.textContent?.trim() ||
          "";
        break;
      }
      if (!label) {
        hide();
        // Virtual rows behind the thumb land after the scroll events stopped;
        // keep polling briefly instead of letting the bubble go blank just
        // because the grid had not swapped its rows in yet.
        if (retryBudget > 0 && Date.now() - lastWheelAt > 350) {
          retryBudget -= 1;
          if (retryTimer !== null) window.clearTimeout(retryTimer);
          retryTimer = window.setTimeout(() => {
            retryTimer = null;
            update();
          }, 150);
        }
        return;
      }
      retryBudget = 5;

      // Park the bubble beside the scrollbar thumb: estimate its travel the
      // same way the native thumb does and centre the bubble on it.
      const trackHeight = host.clientHeight;
      const thumbHeight = Math.max(24, (trackHeight * trackHeight) / host.scrollHeight);
      const thumbTop = (host.scrollTop / overflow) * Math.max(0, trackHeight - thumbHeight);
      const containerTop = hint.parentElement?.getBoundingClientRect().top ?? hostRect.top;
      hint.textContent = label;
      hint.style.top = `${hostRect.top - containerTop + thumbTop + thumbHeight / 2}px`;
      hint.style.right = `${Math.max(0, host.offsetWidth - host.clientWidth) + 10}px`;
      hint.classList.add("is-visible");
      if (hideTimer !== null) window.clearTimeout(hideTimer);
      hideTimer = window.setTimeout(hide, HIDE_DELAY_MS);
    };

    const handleWheel = () => {
      lastWheelAt = Date.now();
    };
    // A press starts a thumb drag: whatever happened before must not label the
    // scroll events that follow as wheel panning.
    const handlePointerDown = () => {
      lastWheelAt = Number.NEGATIVE_INFINITY;
    };
    const handleScroll = () => {
      if (Date.now() - lastWheelAt <= 350) {
        retryBudget = 0;
        if (retryTimer !== null) {
          window.clearTimeout(retryTimer);
          retryTimer = null;
        }
        hide();
        return;
      }
      retryBudget = 5;
      if (frame) return;
      frame = window.requestAnimationFrame(update);
    };

    host.addEventListener("wheel", handleWheel, { passive: true });
    host.addEventListener("mousedown", handlePointerDown, { passive: true });
    host.addEventListener("scroll", handleScroll, { passive: true });
    return () => {
      if (frame) window.cancelAnimationFrame(frame);
      if (hideTimer !== null) window.clearTimeout(hideTimer);
      if (retryTimer !== null) window.clearTimeout(retryTimer);
      host.removeEventListener("wheel", handleWheel);
      host.removeEventListener("mousedown", handlePointerDown);
      host.removeEventListener("scroll", handleScroll);
    };
  }, [scrollHostRef]);

  return <div ref={hintRef} className="grid-scroll-hint" aria-hidden="true" />;
}
