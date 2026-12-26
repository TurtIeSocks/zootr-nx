import { Menu } from "@tauri-apps/api/menu";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { commands, type DockSide, type PopMode, type Show } from "@/bindings";
import {
  BACKGROUNDS,
  onlyInPlay,
  shows,
  showsMap,
  takesClicks,
} from "@/features/window-frame/overlay";
import { useUi } from "@/stores/ui";

/** Each side of the game a pop out can dock to. */
const SIDES: [DockSide, string][] = [
  ["left", "Left of the game"],
  ["right", "Right of the game"],
  ["top", "Above the game"],
  ["bottom", "Below the game"],
];

/** How a map's Look shows its controls. */
const CONTROLS: ["shown" | "fade", string][] = [
  ["shown", "Always shown"],
  ["fade", "Fade until hovered"],
];

/** When an overlay can show. */
const SHOWS: [Show, string][] = [
  ["always", "Always"],
  ["toggle", "Left stick click toggles it"],
  ["held", "While left stick is held in"],
];

const OPACITIES = [1, 0.8, 0.6, 0.4, 0.2];
const SCALES = [0.5, 0.75, 1, 1.25, 1.5, 2];
const percent = (n: number) => `${Math.round(n * 100)}%`;

/** The menu last shown, freed when the next one opens: its items' actions
 * must outlive the popup's promise. */
let shown: Menu | undefined;

/** An item of the mode menu: a pick (checked or not), a submenu of its
 * own items, a line of text (no action), or a separator. Shaped as the
 * native menu takes it, so the dev panel's list for the controller shows
 * the same picks. */
export type ModeItem =
  | { item: "Separator" }
  | {
      text: string;
      checked?: boolean;
      enabled?: boolean;
      action?: () => void;
      items?: ModeItem[];
    };

/** A checked item per choice, picking it with `pick`. */
const choices = <T>(
  list: [T, string][],
  now: T | null,
  pick: (v: T) => void,
  enabled = true,
): ModeItem[] =>
  list.map(([v, text]) => ({
    text,
    checked: v === now,
    enabled,
    action: () => pick(v),
  }));

/**
 * The mode menu's items: Window, Floating, Overlay, then Docked's sides
 * (each unpickable, with why, where the game's window can't be found or
 * only one window shows). An overlay adds Arrange, when it shows and
 * whether it takes clicks. Every mode has its Look (a map's with
 * Controls), and Close.
 */
export async function modeItems(): Promise<ModeItem[]> {
  const [refused, arranging] = await Promise.all([
    commands.modesRefused(),
    commands.overlayArranging(),
  ]);
  const { game, beside } = refused;
  const { mode, side, show, inPlay, clicks, look } = useUi.getState().pop;
  const pick = (next: PopMode, at?: DockSide) => {
    useUi.setPath("pop.mode", next);
    if (at) useUi.setPath("pop.side", at);
  };
  const overlay: ModeItem[] =
    mode === "overlay"
      ? [
          { item: "Separator" as const },
          {
            text: arranging ? "Done arranging" : "Arrange overlays",
            enabled: !beside,
            action: () => void commands.overlayArrange(!arranging),
          },
          {
            text: "Shows",
            items: choices(SHOWS, shows(show), (s) =>
              useUi.setPath("pop.show", s),
            ),
          },
          {
            text: "Only during play",
            checked: onlyInPlay(inPlay),
            action: () => useUi.setPath("pop.inPlay", !onlyInPlay(inPlay)),
          },
          {
            text: "Takes clicks",
            checked: takesClicks(clicks),
            action: () => useUi.setPath("pop.clicks", !takesClicks(clicks)),
          },
        ]
      : [];
  return [
    {
      text: "Window",
      checked: mode === "window",
      action: () => pick("window"),
    },
    {
      text: "Floating",
      checked: mode === "floating",
      enabled: !beside,
      action: () => pick("floating"),
    },
    {
      text: "Overlay on the game",
      checked: mode === "overlay",
      enabled: !game,
      action: () => pick("overlay"),
    },
    {
      text: "Docked",
      enabled: !game && !beside,
      items: choices(SIDES, mode === "docked" ? side : null, (s) =>
        pick("docked", s),
      ),
    },
    ...[game, beside].flatMap((why) =>
      why ? [{ text: why, enabled: false }] : [],
    ),
    ...overlay,
    { item: "Separator" as const },
    {
      text: "Look",
      items: [
        {
          text: "Background",
          items: choices(BACKGROUNDS, look.background, (b) =>
            useUi.setPath("pop.look.background", b),
          ),
        },
        {
          text: "Opacity",
          items: choices(
            OPACITIES.map((o) => [o, percent(o)]),
            look.opacity,
            (o) => useUi.setPath("pop.look.opacity", o),
          ),
        },
        {
          text: "Scale",
          items: choices(
            SCALES.map((s) => [s, percent(s)]),
            look.scale,
            (s) => useUi.setPath("pop.look.scale", s),
          ),
        },
        ...(showsMap()
          ? [
              {
                text: "Controls",
                items: choices(CONTROLS, look.controls, (c) =>
                  useUi.setPath("pop.look.controls", c),
                ),
              },
            ]
          : []),
      ],
    },
    { item: "Separator" as const },
    { text: "Close", action: () => void getCurrentWindow().close() },
  ];
}

/**
 * Opens the mode menu at the cursor, as a system menu so it isn't cut to a
 * collapsed window's bar. Over the fullscreen game the app lets it open
 * there (`popOutMenu`). The bar's button, the dev header's and a
 * right-click all open it.
 */
export async function openModeMenu(): Promise<void> {
  const menu = await Menu.new({
    items: await modeItems(),
  });
  void shown?.close();
  shown = menu;
  await commands.popOutMenu(true);
  try {
    await menu.popup();
  } finally {
    void commands.popOutMenu(false);
  }
}
