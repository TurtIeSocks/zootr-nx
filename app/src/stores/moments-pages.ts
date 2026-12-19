import type { SaveEdit, SlotRow } from "@/bindings";
import type { Level } from "@/lib/map/levels";

/** A switch of save slots waiting on Discard: the slot asked for, the one
 * it leaves, and how many changes it drops. */
export interface Asking {
  to: SlotRow;
  from: number | null;
  n: number;
}

/** Where the items editor is drawn. */
export type ItemsPlace = "save" | "settings" | "dev" | "goal";

/** Where the map view is drawn. */
export type MapPlace = "panel" | "plando";

/** The Save page's moments. */
export interface SaveMoments {
  /** Reads the slot again when it moves. */
  version?: number;
  /** What the last save changed and where the old file went. */
  done?: SaveEdit;
  /** The stamp of a file the game wrote since it was read. */
  stale?: number;
  /** The slot switch the Discard dialog asks about. Outlives the dialog's
   * closing, so it reads the same while it fades out. */
  asking?: Asking;
  /** The Discard dialog shows. */
  open?: boolean;
}

/** The map view's moments in one place it is drawn. */
export interface MapViewMoments {
  /** What is typed in the area search. */
  query?: string;
  /** The area search has focus. */
  open?: boolean;
  /** The pictures of the level that failed to load. */
  missing?: string[];
  /** The panes shown before this one, oldest first, for back. */
  back?: Level[];
}

/** Save's, the map view's, the items editor's, setup's and the targets' dialogs and drafts: state one part of a page writes and another reads, kept in
 * the shell store (`useShell.pages`) so each reader subscribes for itself.
 * Not saved. */
export type PagesMoments = {
  save?: SaveMoments;
  /** The items editor's error above its grid, by where it is drawn. */
  itemsEditor?: Partial<Record<ItemsPlace, { error?: string }>>;
  /** The map view's, by where it is drawn. */
  mapView?: Partial<Record<MapPlace, MapViewMoments>>;
  /** The way each dungeon floor is drawn, as its pickers chose: the Water Temple's level by seed and
   * dungeon, so it holds across floors, and the state by seed, dungeon and
   * floor. A new seed starts from the first. */
  mapVariants?: {
    water?: Record<string, number>;
    state?: Record<string, number>;
    /** Dungeons picked by hand, by seed: they stop following the game. */
    manual?: Record<string, boolean | undefined>;
  };
  /** The Summed up step of a check's card. */
  summedUp?: {
    /** Every set shows, not the cheapest few. */
    all?: boolean;
  };
  targets?: {
    /** The Import dialog of the targets pane shows. */
    importing?: boolean;
    /** The game dump path typed and not saved yet. */
    gamePath?: string;
  };
};
