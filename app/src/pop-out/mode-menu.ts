import { Menu } from "@tauri-apps/api/menu";
import { commands, type DockSide, type PopMode } from "@/bindings";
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

/** The menu last shown, freed when the next one opens: its items' actions
 * must outlive the popup's promise. */
let shown: Menu | undefined;

/**
 * Opens the mode menu at the cursor, as a system menu so it isn't cut to a
 * collapsed window's bar: Window, Floating, then each side Docked can take
 * (unpickable, with why, where the game's window can't be found). The bar's
 * button, the dev header's and a right-click all open it.
 */
export async function openModeMenu(): Promise<void> {
  const why = await commands.dockRefused();
  const { mode, side } = useUi.getState().pop;
  const pick = (next: PopMode, at?: DockSide) => () => {
    useUi.setPath("pop.mode", next);
    if (at) useUi.setPath("pop.side", at);
  };
  const menu = await Menu.new({
    items: [
      ...MODES.map(([m, text]) => ({
        text,
        checked: mode === m,
        action: pick(m),
      })),
      { item: "Separator" as const },
      { text: "Docked", enabled: false },
      ...SIDES.map(([s, text]) => ({
        text,
        checked: mode === "docked" && side === s,
        enabled: !why,
        action: pick("docked", s),
      })),
      ...(why ? [{ text: why, enabled: false }] : []),
    ],
  });
  void shown?.close();
  shown = menu;
  await menu.popup();
}
