import type { LucideIcon } from "lucide-react";

/** One result: what it shows. What it does is the caller's. */
export interface PaletteItem {
  /** Unique among the items. */
  id: string;
  /** The id of the group it lists under. */
  group: string;
  icon: LucideIcon;
  title: string;
  /** Where it sits, shown before the title: a docs site's trail. */
  trail?: string[];
  /** One line under the title. */
  body?: string;
  /** Greyed, for one that can't run now. */
  muted?: boolean;
}

/** A group's id and heading. */
export interface PaletteGroup {
  id: string;
  title: string;
}

/** A key the footer explains. */
export interface PaletteKey {
  keys: string[];
  label: string;
}

/** A group's shown items and how many more it has. */
export interface Shown<T> {
  group: PaletteGroup;
  items: T[];
  more: number;
}
