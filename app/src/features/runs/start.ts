/** What a new playthrough's settings start from. */
export type StartKind = "defaults" | "favorite" | "run" | "share" | "slot";

/** The choice and what each row's picker holds. */
export interface Start {
  kind: StartKind;
  /** The favorite's name. */
  favorite: string;
  /** The playthrough's id. */
  run: string;
  /** The share string or seed number typed in, or "". */
  share: string;
  /** The slot's `.apznx`, or "". */
  file: string;
}
