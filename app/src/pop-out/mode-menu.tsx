import { useEffect, useState } from "react";
import { commands, type DockSide, type PopMode } from "@/bindings";
import {
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
} from "@/components/ui/dropdown-menu";
import { useUi } from "@/stores/ui";

/** The modes picked outright, and what they're called. Docked is picked
 * by its side. */
const MODES: [PopMode, string][] = [
  ["window", "Window"],
  ["floating", "Floating"],
];

/** Each side of the game a pop out can dock to. */
const SIDES: [DockSide, string][] = [
  ["left", "Left of the game"],
  ["right", "Right of the game"],
  ["top", "Above the game"],
  ["bottom", "Below the game"],
];

/**
 * The mode picks, for a menu's content: Window, Floating, then each side
 * Docked can take (unpickable, with why, where the game's window can't be
 * found). The same in the bar's menu and the right-click one.
 */
export function ModeItems() {
  const [mode] = useUi.usePath("pop.mode");
  const [side] = useUi.usePath("pop.side");
  const [why, setWhy] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    void commands.dockRefused().then((w) => {
      if (live) setWhy(w);
    });
    return () => {
      live = false;
    };
  }, []);

  const value = mode === "docked" ? `docked:${side}` : mode;
  const pick = (v: string) => {
    const [next, at] = v.split(":") as [PopMode, DockSide | undefined];
    useUi.setPath("pop.mode", next);
    if (at) useUi.setPath("pop.side", at);
  };

  return (
    <DropdownMenuRadioGroup value={value} onValueChange={pick}>
      {MODES.map(([m, name]) => (
        <DropdownMenuRadioItem key={m} value={m}>
          {name}
        </DropdownMenuRadioItem>
      ))}
      <DropdownMenuSeparator />
      <DropdownMenuLabel>Docked</DropdownMenuLabel>
      {SIDES.map(([s, name]) => (
        <DropdownMenuRadioItem key={s} value={`docked:${s}`} disabled={!!why}>
          {name}
        </DropdownMenuRadioItem>
      ))}
      {why && <p className="px-2 py-1.5 text-ink-faint text-xs">{why}</p>}
    </DropdownMenuRadioGroup>
  );
}
