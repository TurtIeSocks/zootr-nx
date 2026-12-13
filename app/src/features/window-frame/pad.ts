import { useEffect } from "react";
import { commands, events, type PadButton, type PadPressed } from "@/bindings";
import { listening } from "@/features/window-frame/overlay";

/** A box on the page, as `getBoundingClientRect` gives it. */
export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export type Dir = "up" | "down" | "left" | "right";

/** How far apart two spans are along an axis, 0 where they overlap. */
const apart = (a0: number, a1: number, b0: number, b1: number) =>
  Math.max(0, b0 - a1, a0 - b1);

/**
 * The box nearest `from` that way, by index: one whose middle is past
 * `from`'s that way, the gap that way counting once and the gap across it
 * twice, so a control in line beats a nearer one off to the side.
 */
export function nearest(from: Box, boxes: Box[], dir: Dir): number | undefined {
  const across = dir === "up" || dir === "down";
  const sign = dir === "down" || dir === "right" ? 1 : -1;
  const mid = (b: Box) =>
    across ? (b.top + b.bottom) / 2 : (b.left + b.right) / 2;
  let best: number | undefined;
  let score = Infinity;
  boxes.forEach((b, i) => {
    if ((mid(b) - mid(from)) * sign <= 0) return;
    const [along, side] = across
      ? [
          apart(from.top, from.bottom, b.top, b.bottom),
          apart(from.left, from.right, b.left, b.right),
        ]
      : [
          apart(from.left, from.right, b.left, b.right),
          apart(from.top, from.bottom, b.top, b.bottom),
        ];
    const s = along + 2 * side;
    if (s < score) [best, score] = [i, s];
  });
  return best;
}

/** What the controller can land on. */
const FOCUSABLE = [
  "button",
  "a[href]",
  "input:not([type=hidden])",
  "select",
  "textarea",
  "[role=menuitem]",
  "[role=menuitemcheckbox]",
  "[role=menuitemradio]",
  "[role=option]",
  "[role=slider]",
  "[tabindex]:not([tabindex='-1'])",
].join(",");
/** What opens over the page and holds the controller while it's open. */
const LAYER =
  "[data-radix-popper-content-wrapper],[role=dialog],[role=menu],[role=listbox]";
/** The layers open now, oldest first: a tooltip shares a popover's
 * wrapper but holds nothing. */
const layers = () =>
  [...document.querySelectorAll(LAYER)].filter(
    (l) => !l.querySelector("[role=tooltip]"),
  );
/** The controller's place, outlined while it drives the page. */
const MARK = "data-pad-focus";

/** Input types that take typing; the rest (a checkbox, a slider) don't. */
const TEXT = new Set([
  "",
  "text",
  "search",
  "number",
  "email",
  "url",
  "password",
  "tel",
]);

/** Whether `el` is somewhere to type: a floating pop out takes key for it,
 * and A on it hands it the keyboard. */
export function typing(el: Element | null): boolean {
  if (el instanceof HTMLTextAreaElement) return true;
  if (el instanceof HTMLInputElement) return TEXT.has(el.type);
  return el instanceof HTMLElement && el.isContentEditable;
}

/** The top layer open over the page, or the page. */
const scope = () => layers().at(-1) ?? document.body;

const usable = (el: Element) =>
  !el.closest("[hidden],[inert],[aria-hidden=true]") &&
  !(el as HTMLButtonElement).disabled &&
  el.getAttribute("aria-disabled") !== "true";

/** Where the controller is, kept on the page. */
function cursor(): HTMLElement | undefined {
  const within = scope();
  const all = [...within.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(
    usable,
  );
  const marked = document.querySelector<HTMLElement>(`[${MARK}]`);
  if (marked && all.includes(marked)) return marked;
  // A layer just opened, or the page lost what was marked: start where
  // focus is (a popover focuses its first control), or at the top.
  const focused = document.activeElement as HTMLElement | null;
  const start = focused && all.includes(focused) ? focused : all[0];
  if (start) mark(start);
  return undefined;
}

function mark(el: HTMLElement) {
  for (const m of document.querySelectorAll(`[${MARK}]`))
    m.removeAttribute(MARK);
  el.setAttribute(MARK, "");
  el.scrollIntoView?.({ block: "nearest", inline: "nearest" });
}

/** Steps the value of a control that has one, left or right: true if it
 * did. */
function step(el: HTMLElement, by: 1 | -1): boolean {
  if (el.getAttribute("role") === "slider") {
    const key = by > 0 ? "ArrowRight" : "ArrowLeft";
    el.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }));
    return true;
  }
  if (el instanceof HTMLSelectElement) {
    const at = el.selectedIndex + by;
    if (at < 0 || at >= el.options.length) return true;
    el.selectedIndex = at;
    el.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }
  if (el instanceof HTMLInputElement && ["number", "range"].includes(el.type)) {
    if (by > 0) el.stepUp();
    else el.stepDown();
    el.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  }
  return false;
}

const DIRS: Partial<Record<PadButton, Dir>> = {
  up: "up",
  down: "down",
  left: "left",
  right: "right",
};

/** What the page does besides moving: L and R step through its sections. */
export interface PadOptions {
  section?: (by: 1 | -1) => void;
}

/** Acts on one press of the controller. */
export function press(button: PadButton, { section }: PadOptions = {}) {
  document.documentElement.dataset.pad = "";
  const dir = DIRS[button];
  if (dir) {
    const at = cursor();
    if (!at) return;
    if (
      (dir === "left" || dir === "right") &&
      step(at, dir === "left" ? -1 : 1)
    )
      return;
    const all = [...scope().querySelectorAll<HTMLElement>(FOCUSABLE)].filter(
      (el) => el !== at && usable(el),
    );
    const box = (el: Element) => el.getBoundingClientRect();
    const next = nearest(box(at), all.map(box), dir);
    if (next !== undefined) mark(all[next] as HTMLElement);
    return;
  }
  if (button === "l" || button === "r")
    return section?.(button === "l" ? -1 : 1);
  if (button === "a") {
    const at = cursor();
    if (!at) return;
    if (typing(at)) at.focus();
    else at.click();
    return;
  }
  // B: shut what's open over the page, else put the panel down.
  if (layers().length) {
    const on = document.activeElement ?? document.body;
    on.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
    );
  } else {
    void commands.overlayPutDown();
  }
}

/** Whether the controller drives the page now: from its last press until
 * the pointer's next. */
export const padDriven = () => "pad" in document.documentElement.dataset;

/** Lets the controller drive the page while the app hands it over
 * (`pad-pressed`). */
export function usePad(options: PadOptions) {
  useEffect(() => {
    const off = () => delete document.documentElement.dataset.pad;
    window.addEventListener("pointerdown", off, true);
    const stop = listening(
      (cb) => events.padPressed.listen(cb),
      ({ button }: PadPressed) => press(button, options),
    );
    return () => {
      window.removeEventListener("pointerdown", off, true);
      stop();
    };
  }, [options]);
}
