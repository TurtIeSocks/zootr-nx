import type { GoalCard } from "@/bindings";
import type { SetKinds } from "@/lib/saved-sets";

/** A goal card open in the goal builder's dialog: the card as picked so
 * far, and where Save puts it (over card `at`, after the others, or as the
 * whole goal). */
export type GoalEdit = {
  at: number | "new" | "rebuild";
  card: GoalCard;
};

/** Which place draws a palette: its highlight is kept apart for each. */
export type PaletteAt = "dev" | "find";

/** Which draft a saved sets card keeps sets of: what it asks is kept apart
 * for each. */
export type SetsKind = keyof SetKinds;

/** Settings' panes and the pieces several pages show (the palette, saved sets, the app menu): state one part of a page writes and another reads, kept in
 * the shell store (`useShell.settings`) so each reader subscribes for itself.
 * Not saved. */
export type SettingsMoments = {
  colors?: {
    /** The HUD preview's switches. Reset when it unmounts. */
    hud?: {
      /** Low health pulses the hearts. */
      low?: boolean;
      /** Using magic lights the meter's glow. */
      magic?: boolean;
    };
    /** The texture wipe's divider, as a percent from the left. Lives for the
     * session: a visit to the Model tab and back keeps it. */
    wipe?: number;
  };
  locations?: {
    /** The filter over the checks. Reset when the pane unmounts. */
    query?: string;
    /** The areas that are open. Reset when the pane unmounts. */
    open?: ReadonlySet<string>;
  };
  plando?: {
    /** The drawer's search. Reset when the drawer unmounts. */
    query?: string;
    /** The Pin an Item row's check and item. Reset when it unmounts. */
    add?: { check?: string; item?: string };
    /** The map card's item picker. Seeded on mount, reset when it unmounts. */
    pin?: { item?: string };
  };
  /** Each goal setting's open card, by setting id. Reset when its dialog
   * closes. */
  goal?: Partial<Record<string, { edit?: GoalEdit }>>;
  /** The scope banner's New playthrough dialog is open. */
  scope?: { asking?: boolean };
  /** The Quest Step card: how many Moves were sent. */
  questStep?: { round?: number };
  /** The app menu's What's new dialog is open. */
  menu?: { changelog?: boolean };
  /** The seed history rescue: why the last way out failed. */
  rescue?: { failed?: string };
  /** The set waiting on a saved sets card's replace dialog, by card. */
  savedSets?: Partial<Record<SetsKind, { asking?: string }>>;
  /** Each palette's highlight, by place. `key` is the query and scope it was
   * set under, `id` the result it holds, `hit` the result drawn highlighted
   * (the top one while `id` isn't among the results). */
  palette?: Partial<
    Record<PaletteAt, { key?: string; id?: string; hit?: string }>
  >;
};
