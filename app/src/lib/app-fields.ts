import type { TopicId } from "@/lib/help-topics";

/** One of the app's own settings: its control's id and its words, which
 * its page and the search share. */
export interface AppField {
  id: string;
  label: string;
  description: string;
  /** A help bubble beside the label. */
  help?: TopicId;
}

/** The App › Settings page's fields, in its order. */
export const APP_FIELDS = {
  game: {
    id: "game",
    label: "Game Dump",
    help: "game-dump",
    description:
      "The .nup of your own copy of the game, with the 1.1.1 update. Save extracts the files zootr reads into a cache, which takes a few seconds the first time. A folder of already extracted romfs works too: paste its path.",
  },
  gameAssets: {
    id: "game-assets",
    label: "Icons from the Game Dump",
    description:
      "Draws the item tracker's icons from your own copy of the game instead of zootr-nx's. zootr-nx doesn't include any of the game's art: the icons are read from your game dump, on this computer",
  },
  updateCheck: {
    id: "update-check",
    label: "Check for Updates",
    description:
      "Asks GitHub for the latest release at launch and every 6 hours, and the sidebar says when a newer one is out. Off, the app never contacts GitHub.",
  },
  quickReports: {
    id: "quick-reports",
    label: "Quick Reports",
    description:
      "Click the left stick twice, quickly, while you play to save a bug report: a picture of the game, where Link is, his latest checks, the save and the logs. Two beeps say it's saved, and you play on. Nothing is sent anywhere, and the zip holds the spoiler but not the picture.",
  },
  devTools: {
    id: "dev-tools",
    label: "Developer Tools",
    description:
      "Shows the dev panel and the targets' fields for scripted play.",
  },
} satisfies Record<string, AppField>;

/** The Mods page's fields, in its order. */
export const MOD_FIELDS = {
  mods: {
    id: "mods",
    label: "Mods",
    description:
      "Models, textures, sounds and text, layered over every seed. Drag to reorder: higher wins where mods overlap. The seed's own changes (item names, hints) win over every mod, and your colors and audio apply on top.",
  },
  randomizerTab: {
    id: "randomizer-tab",
    label: "In-Game Randomizer Tab",
    description:
      "Adds the Randomizer tab to the − menu. Turn it off to play alongside a mod that changes the − menu's tabs, such as a co-op mod. Changing this changes the game patch: the next seed you install rebuilds the game on a target that bakes patches in (a few minutes), and the change applies from that seed on.",
  },
} satisfies Record<string, AppField>;

/** The editor the map's dev mode opens logic files in: shown only with
 * developer tools on, so the search leaves it out. */
export const EDITOR_FIELD: AppField = {
  id: "editor",
  label: "Editor Command",
  description:
    "What the map's Debug runs to open a logic file at a line: {path} and {line} are filled in, like code -g {path}:{line}. Empty, the file opens in your default app for .toml, at its top.",
};
