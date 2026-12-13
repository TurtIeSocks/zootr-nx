import type { SaveSlot } from "@/bindings";

/** Time played as a clock, from seconds: "2:00:46". */
export function clockFor(seconds: number): string {
  const h = Math.floor(seconds / 3600);
  const m = Math.floor(seconds / 60) % 60;
  const s = seconds % 60;
  const two = (n: number) => String(n).padStart(2, "0");
  return `${h}:${two(m)}:${two(s)}`;
}

/** When a save was written, from seconds: "Dec 10 00:01". */
export function savedAt(seconds: number): string {
  const at = new Date(seconds * 1000);
  const day = at.toLocaleDateString("en-US", {
    month: "short",
    day: "numeric",
  });
  const time = at.toLocaleTimeString("en-US", {
    hour: "2-digit",
    minute: "2-digit",
    hourCycle: "h23",
  });
  return `${day} ${time}`;
}

/** A slot as the picker says it: "Slot 2 · 2:00:46 · saved Dec 10 00:01". */
export function slotText(slot: SaveSlot): string {
  const played = slot.played === null ? [] : [clockFor(slot.played)];
  return [slot.label, ...played, `saved ${savedAt(slot.saved)}`].join(" · ");
}

/** What each snapshot was taken before, by the word its folder holds. */
const WHY: Record<string, string> = {
  launch: "Before a launch",
  reinstall: "Before a reinstall",
  seed: "Before a seed change",
  restore: "Before a restore",
  return: "Before a copy back from the game",
  old: "Kept by an earlier version",
  wiped: "Wiped by a reroll",
};

/** Why a snapshot was taken, in words. */
export const whyText = (why: string) => WHY[why] ?? why;
