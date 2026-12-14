/** Where {@link BuildOverview} is drawn, each with its own search. */
export type OverviewPlace = "settings" | "locked";

/** Play's, Playthroughs', the generate steps' and the runs' dialogs and drafts: state one part of a page writes and another reads, kept in
 * the shell store (`useShell.play`) so each reader subscribes for itself.
 * Not saved. */
export type PlayMoments = {
  generate?: {
    /** The name dialog's drafts, seeded when it opens. */
    name?: { name?: string; note?: string };
    /** The Save as favorite dialog is open. */
    favorite?: boolean;
    /** The build overview's search and Show Defaults Too, by where it's drawn. */
    overview?: Partial<
      Record<OverviewPlace, { query?: string; defaults?: boolean }>
    >;
  };
  runs?: {
    /** The Change seed dialog's choice and the seed asked for. */
    changeSeed?: { pick?: "random" | "given"; text?: string };
  };
  playthroughs?: {
    /** The new playthrough dialog is open. */
    creating?: boolean;
    /** The Restore vanilla question is open. */
    restoring?: boolean;
  };
  play?: {
    /** Which of the Generate menu's dialogs is open. */
    generate?: "seed" | "share";
    /** Why the log couldn't be copied. */
    apLogError?: string;
    /** The room's password shows. */
    passwordShown?: boolean;
    /** The locked settings' View is open, and the new playthrough dialog. */
    locked?: { open?: boolean; creating?: boolean };
    /** Why the apworld couldn't be saved. */
    apworldError?: string;
  };
};
