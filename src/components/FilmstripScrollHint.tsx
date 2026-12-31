import { useEffect, useRef, type RefObject } from "react";

import "./filmstripScrollHint.css";

const HIDE_DELAY_MS = 900;

type FilmstripHintTile = {
  position: number;
  /** The same sort-key context line the grid card shows, e.g. "拍摄时间：2026/08/06". */
  label: string;
};

type FilmstripScrollHintProps = {
  scrollHostRef: RefObject<HTMLDivElement | null>;
  tiles: FilmstripHintTile[];
  tilePitch: number;
  /**
   * Global result count while the strip pins tiles to their absolute result
   * position (ungrouped mode); null while the strip only keeps a local window.
   * Only used to clamp the thumb's mapped position.
   */
  totalCount: number | null;
};

/**
 * Scroll-scrubber bubble for the single-preview filmstrip: parks above the
 * horizontal scrollbar thumb while the thumb is being dragged and shows the
 * same sort-key context line the grid's scroll bubble shows for that photo —
 * "拍摄时间：2026/08/06", or "光圈：f/5.6" when sorted by aperture — so the
 * thumb position reads identically in both views. Wheel scrolling moves the
 * strip, not the scrubber, so it stays silent. Mirrors GridScrollHint.
 */
export function FilmstripScrollHint({
  scrollHostRef,
  tiles,
  tilePitch,
  totalCount,
}: FilmstripScrollHintProps) {
  const hintRef = useRef<HTMLDivElement | null>(null);
  // Kept across effect re-runs (a window landing re-renders `tiles`): wheel
  // suppression must survive them, and the warm-scrub marker below needs them.
  const lastWheelAtRef = useRef(Number.NEGATIVE_INFINITY);
  const lastScrubAtRef = useRef(Number.NEGATIVE_INFINITY);

  useEffect(() => {
    const host = scrollHostRef.current;
    const hint = hintRef.current;
    if (!host || !hint) return undefined;

    let hideTimer: number | null = null;

    const hide = () => {
      hint.classList.remove("is-visible");
    };

    const labelFor = (position: number): string =>
      tiles.find((candidate) => candidate.position === position)?.label.trim() ?? "";

    const update = () => {
      const hostRect = host.getBoundingClientRect();
      const overflow = host.scrollWidth - host.clientWidth;
      if (hostRect.width <= 0 || overflow <= 1 || tilePitch <= 0) {
        hide();
        return;
      }

      // Absolute mode maps the thumb straight onto the result index; the
      // windowed strip offsets by the first loaded tile's position instead.
      const firstPosition = totalCount !== null ? 0 : (tiles[0]?.position ?? 0);
      const rawPosition = firstPosition + Math.round(host.scrollLeft / tilePitch);
      const position =
        totalCount !== null && totalCount > 0
          ? Math.min(Math.max(0, rawPosition), totalCount - 1)
          : Math.max(0, rawPosition);
      const label = labelFor(position);
      if (!label) {
        hide();
        return;
      }

      // Park the bubble on the horizontal thumb: estimate its travel the same
      // way the native thumb does and centre the bubble on it.
      const trackWidth = host.clientWidth;
      const thumbWidth = Math.max(24, (trackWidth * trackWidth) / host.scrollWidth);
      const thumbLeft = (host.scrollLeft / overflow) * Math.max(0, trackWidth - thumbWidth);
      const containerRect = hint.parentElement?.getBoundingClientRect() ?? hostRect;
      hint.textContent = label;
      hint.style.left = `${hostRect.left - containerRect.left + thumbLeft + thumbWidth / 2}px`;
      hint.style.top = `${hostRect.top - containerRect.top}px`;
      hint.classList.add("is-visible");
      if (hideTimer !== null) window.clearTimeout(hideTimer);
      hideTimer = window.setTimeout(hide, HIDE_DELAY_MS);
    };

    // Update synchronously: scroll events are already frame-coalesced, and a
    // deferred frame could be cancelled by a window reload re-rendering before
    // it fired, silently dropping the bubble for the position landed on.
    // Wheel scrolling is strip panning, not scrubbing: keep the bubble silent
    // (and retire one left over from a thumb drag) for it.
    const handleWheel = () => {
      lastWheelAtRef.current = Date.now();
    };
    // A press starts a thumb drag: whatever happened before must not label the
    // scroll events that follow as wheel panning.
    const handlePointerDown = () => {
      lastWheelAtRef.current = Number.NEGATIVE_INFINITY;
    };
    const handleScroll = () => {
      if (Date.now() - lastWheelAtRef.current <= 350) {
        hide();
        return;
      }
      lastScrubAtRef.current = Date.now();
      update();
    };

    host.addEventListener("wheel", handleWheel, { passive: true });
    host.addEventListener("mousedown", handlePointerDown, { passive: true });
    host.addEventListener("scroll", handleScroll, { passive: true });
    // The window behind the thumb fills in after the scroll events stopped; a
    // scrub still inside its display window must not stay blank (or stale) just
    // because the label was unknown at scroll time.
    if (
      hint.classList.contains("is-visible") ||
      Date.now() - lastScrubAtRef.current <= HIDE_DELAY_MS
    ) {
      update();
    }
    return () => {
      if (hideTimer !== null) window.clearTimeout(hideTimer);
      host.removeEventListener("wheel", handleWheel);
      host.removeEventListener("mousedown", handlePointerDown);
      host.removeEventListener("scroll", handleScroll);
    };
  }, [scrollHostRef, tilePitch, tiles, totalCount]);

  return <div ref={hintRef} className="filmstrip-scroll-hint" aria-hidden="true" />;
}
