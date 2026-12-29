import type {
  DevClears,
  DevDrafts,
  DevHalves,
  DevLinkDraft,
  DevRoom,
  DoorEnd,
  SaveEdit,
  SlotRow,
} from "@/bindings";
import type { Ends } from "@/lib/map/arrows";
import type { Level } from "@/lib/map/levels";
import type { Corner, Rings } from "@/lib/map/rings";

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

/** Something the map's backend is busy with. */
export interface Work {
  id: number;
  /** What it's doing, in words. */
  what: string;
  /** When it began, as `Date.now()` has it. */
  since: number;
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

/** Squares of ground painted on the 3D map, by where each is seen from
 * above: x, y and z of its middle, then how high its corners are. */
export type Painted = ReadonlyMap<string, Float32Array>;

/** A draft zone. */
export interface Draft {
  squares: Painted;
  /** How many things are placed on it. */
  holds: number;
  /** The dungeon floor most of it is on, none off a dungeon. */
  floor: string | null;
}

/** How draft zones are cut: the paint's own choices, as they were then. */
export type DraftCut = Pick<
  PaintMoments,
  "step" | "shore" | "apart" | "fill" | "jumps"
>;

/** What's picked on the paint card, kept from one opening to the next. */
export type PaintPicks = Pick<
  PaintMoments,
  | "size"
  | "step"
  | "shore"
  | "apart"
  | "least"
  | "wide"
  | "fill"
  | "jumps"
  | "full"
>;

/** What the 3D map's paint does with a click or a drag. */
export type PaintTool = "auto" | "gaps" | "bucket" | "brush" | "eraser";

/** The 3D map's paint, while one of its tools is out. */
export interface PaintMoments {
  tool: PaintTool;
  /** How far the brush and the eraser reach, in m. */
  size: number;
  /** The highest ledge paint crosses, in m. */
  step: number;
  /** The bucket stops at a water's edge. */
  shore: boolean;
  /** It stays out of the zones drawn. */
  apart: boolean;
  painted: Painted;
  /** How it stood before each fill and stroke, the last one undone first. */
  past: Painted[];
  /** The ground it's on: an area's at one age. */
  on?: string;
  /** The zone it changes, none for a new one. */
  zone?: PaintedZone;
  /** The zone's ground as it was, once that's read. */
  base?: Painted;
  /** Draft zones of the whole map, once they're worked out. */
  drafts?: Draft[];
  /** The dungeon floor whose drafts are shown and saved, none for all. */
  floor?: string | null;
  /** How those were cut: none once a zone they stay out of changed. */
  cut?: DraftCut;
  /** They're being worked out. */
  drafting?: boolean;
  /** Drafts with nothing placed on them are left out. */
  full: boolean;
  /** The smallest draft shown and saved, in m². */
  least: number;
  /** How wide a gap between zones is closed, in m. */
  wide: number;
  /** Holes in a zone smaller than this are filled, in m². */
  fill: number;
  /** How much of his longest jump drafts count on Link to make, in %. */
  jumps: number;
  /** What each zone takes to close them, once that's read. */
  gaps?: Gap[];
  /** The drafts, or the gaps, are being saved. */
  savingAll?: boolean;
  /** It's being saved. */
  saving?: boolean;
  /** An undo took back its save, which a redo makes again. */
  undone?: boolean;
}

/** The ground a zone takes to meet those beside it. */
export interface Gap {
  zone: DevRoom;
  squares: Painted;
  /** Its outline with it. */
  rings: Rings;
}

/** A zone whose ground is painted, and what it's called. */
export interface PaintedZone {
  map: string;
  room: number;
  part: string;
  label: string;
}

/** A zone's outline being drawn on the map (hand-owned places spec, C4). */
export interface OutlineDraft {
  map: string;
  /** The room's leaf, which the save writes in. */
  leaf: string;
  room: number;
  /** The zone outlined, or none for a new one. */
  zone: string | null;
  /** The floor it's drawn on, none off a dungeon. */
  floor: string | null;
  /** The corners of its ring, in turn: closing it saves it. */
  ring: Corner[];
  /** How the ring stood before each change, the last one undone first. */
  past?: Corner[][];
  /** What a redo brings back, the next one last: the ring as it stood, or
   * the save an undo took back. */
  future?: (Corner[] | "saved")[];
  /** Its ring is closed and being saved. */
  saving?: boolean;
}

/** The floor zones picked to make a zone of (draw the logic spec, 3): all
 * of one map, room and floor. */
export interface ZonePicks {
  map: string;
  /** The game's room number, none on an area's map. */
  room: number | null;
  /** The dungeon floor, none on an area's map. */
  floor: string | null;
  /** Their places in the map's list. */
  ids: number[];
}

/** The zones picked to join into one (auto paint spec, 3). */
export interface JoinPicks {
  map: string;
  /** Each by its pick, the first picked first. */
  zones: string[];
  /** The one kept, by its pick: the first until the card's list says. */
  keep?: string;
}

/** A draft as it's listed and drawn: a link, with the way back where it
 * asks the same, or a check Link fetches. */
export interface DraftLine {
  key: string;
  /** The drafts it stands for, by their keys. */
  keys: string[];
  /** The zone it leaves. */
  from: { room: number; part: string };
  /** The zone a link goes to, or the check's name. */
  to: { room: number; part: string } | string;
  /** How a link goes, none for a check. */
  via: string | null;
  needs: string;
  why: string;
  ends: DevLinkDraft["ends"];
  heights: DevLinkDraft["heights"];
}

/** What's drafted between a map's zones, while it's out. */
export interface LinkDrafts {
  map: string;
  /** They're being found. */
  finding?: boolean;
  /** Those found, the ones dropped left out. */
  found?: DevDrafts;
  /** Those of them the rest cover, by their keys: not shown, nor saved. */
  covered?: string[];
  /** The one picked, by its key. */
  picked?: string;
}

/** A zone being split along a line clicked across it (auto paint spec, 4). */
export interface ZoneSplit {
  zone: DevRoom;
  map: string;
  /** The points clicked, in turn. */
  line: Corner[];
  /** What it would make of the zone, once that's read. */
  would?: DevHalves;
  /** It's being saved. */
  saving?: boolean;
}

/** A map a clear takes, with what it takes away. */
export interface ClearedMap {
  map: string;
  /** The age it's of, none for a map both share. */
  age: "child" | "adult" | null;
  takes: DevClears;
}

/** A clear the dialog asks about (map debug tools spec, 5). */
export interface Clearing {
  /** The area or dungeon. */
  area: string;
  /** The map shown. */
  shown: ClearedMap;
  /** The other age's, where it has one with something to clear. */
  other: ClearedMap | null;
}

/** The room card's sections that open and close. */
export type CardFoldId =
  "zones" | "checks" | "switches" | "links" | "exits" | "places" | "pieces";

/** Why what was clicked can't be taken, if it can't. */
type Refusal = string | undefined;

/** What a card asks for by a click on map `map` (draw the logic spec, 6
 * and 7), on any of its floors, and what's done with it. */
export type MapPick = {
  map: string;
  /** Which of the card's fields asks. */
  by: string;
} & (
  | { want: "switch"; take: (hash: number) => Refusal }
  | { want: "part"; take: (at: DoorEnd) => Refusal }
);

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
  /** Shows the areas the Water Temple changes after it, or before it, as
   * picked by hand, by seed: none while they follow the game. */
  mapAfter?: Record<string, boolean | undefined>;
  /** The 3D map shows a dungeon's every floor, not only those up to the one
   * picked. */
  allFloors?: boolean;
  /** The height the 3D map hides its ground above, by area. */
  mapCut?: Partial<Record<string, number>>;
  /** The outline being drawn, while the card that started it is open. */
  outline?: OutlineDraft;
  /** The saved outlines changed on the map, each by its zone's pick, while
   * the save runs and until the map reads the zone again. */
  zoneEdits?: Partial<Record<string, Rings>>;
  /** The arrows of links moved on the map, by map and arrow, while the save
   * runs and until the map reads the link again. */
  linkEnds?: Partial<Record<string, Ends>>;
  /** Every zone on the map shows its corners to change, not only the one
   * whose card is open, and moves on a drag. */
  editZones?: boolean;
  /** The zone just drawn, by its pick: its card opens ready to name it. */
  naming?: string;
  /** The link just added on the map, by where it goes and its way: the card
   * that opens shows it. */
  linked?: string;
  /** The link being added, by the pick of the part it leaves, and where it
   * goes once that's picked: its card's form is open. */
  linking?: { from: string; to?: string };
  /** The Draw button's pen is out: the map's next click is a new zone's
   * first corner. */
  pen?: boolean;
  /** Which of the room card's sections are open, where one was opened or
   * closed by hand. */
  cardFolds?: Partial<Record<CardFoldId, boolean>>;
  /** The floor zones picked, while their room's card is open. */
  picks?: ZonePicks;
  /** The zones picked to join. */
  joins?: JoinPicks;
  /** The zone being split. */
  split?: ZoneSplit;
  /** The links drafted, not saved yet. */
  linkDrafts?: LinkDrafts;
  /** What the card open asks for on the map. */
  mapPick?: MapPick;
  /** The clear of a map being asked about. */
  clearing?: Clearing;
  /** The map's ruler is out, taking its clicks. */
  ruler?: boolean;
  /** What the map's backend is busy with, the oldest first. */
  working?: Work[];
  /** The 3D map's paint is out, taking its clicks. */
  paint?: PaintMoments;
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
