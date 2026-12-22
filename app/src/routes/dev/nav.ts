import {
  Backpack,
  Box,
  FlaskConical,
  type LucideIcon,
  MapPin,
  Ruler,
  Variable,
} from "lucide-react";
import { useDev } from "@/stores/dev";
import { type DevTab, useUi } from "@/stores/ui";
import { TREE, tabsOf } from "@/tree";

/** Each tab's icon. */
const ICONS: Record<DevTab, LucideIcon> = {
  warp: MapPin,
  actors: Box,
  items: Backpack,
  values: Variable,
  measure: Ruler,
  tests: FlaskConical,
};

/** The tabs, in the tree's order, with their labels and icons. */
export const TABS = tabsOf(TREE.dev).map((tab) => ({
  ...tab,
  icon: ICONS[tab.id],
}));

/** The body's id, which each tab controls. */
export const PANEL = "dev-panel";
/** A tab's id, which labels the body while it's open. */
export const tabId = (tab: DevTab) => `dev-tab-${tab}`;

/** Opens `tab`, its list showing even while the game isn't running. */
export function openTab(tab: DevTab) {
  useUi.setPath("dev.tab", tab);
  useDev.setPath("browsing", true);
}

/** Opens Find anything. */
export const openPalette = () => useDev.setPath("palette", true);
