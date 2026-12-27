import type { Choice, Requires, SettingDef, StartInventory } from "@/bindings";
import { sameEntries } from "@/lib/api";
import type { Settings } from "@/lib/config";
import { count, LISTED } from "@/lib/format";

/** Whether a setting is on: its own value or default, or forced on. */
export function isOn(
  def: SettingDef,
  settings: Settings,
  schema: SettingDef[],
): boolean {
  return forcedOn(def, settings, schema) || ownValue(def, settings);
}

/** A toggle's own value or default, whatever forces it. */
function ownValue(def: SettingDef, settings: Settings): boolean {
  if (def.kind.type !== "toggle") return false;
  const value = settings[def.id];
  return typeof value === "boolean" ? value : def.kind.default;
}

/** `label` without `said`, when it opens with it: "Said: Place" reads
 * "Place". */
const after = (label: string, said: string) =>
  label.startsWith(`${said}: `) ? label.slice(said.length + 2) : label;

/** A setting's label under its section's title, without what the title
 * already says. */
export const listLabel = (def: SettingDef) => after(def.label, def.section);

/** A setting's label on its row, without what its parent's row or its
 * section's title already says. */
export function rowLabel(def: SettingDef, schema: SettingDef[]): string {
  const parent = schema.find((d) => d.id === def.parent);
  return parent ? after(def.label, parent.label) : listLabel(def);
}

/** A choice's picked option, or its default when unset or unknown. */
export function chosen(
  def: SettingDef,
  settings: Settings,
): Choice | undefined {
  if (def.kind.type !== "choice") return undefined;
  const { default: fallback, options } = def.kind;
  const value = settings[def.id];
  return (
    options.find((o) => o.id === value) ??
    options.find((o) => o.id === fallback)
  );
}

/** At most this many options show in place, side by side. */
const SEGMENTS = 3;
/** The longest option label that still fits side by side. */
const SEGMENT_LABEL = 14;

/** A choice's kind. */
export type ChoiceKind = Extract<SettingDef["kind"], { type: "choice" }>;

/** How a choice is drawn. */
export type Control = "switch" | "segmented" | "select";

/** How a choice is drawn, from its schema alone. Two options with a base
 * game one (`off`) are a switch, labelled for the change. Two or three
 * short peers, none the base game, sit side by side. Anything else is a
 * select. */
export const controlFor = ({ options, off }: ChoiceKind): Control => {
  if (options.length === 2 && options.some((o) => o.id === off)) {
    return "switch";
  }
  if (
    !off &&
    options.length >= 2 &&
    options.length <= SEGMENTS &&
    options.every((o) => o.label.length <= SEGMENT_LABEL)
  ) {
    return "segmented";
  }
  return "select";
};

/** The pick a choice's switch turns on: the one that isn't `off`. */
export const switchedOn = (kind: ChoiceKind) =>
  kind.options.find((o) => o.id !== kind.off);

/** Whether `def` is a choice drawn as a switch. */
export const isSwitch = (def: SettingDef) =>
  def.kind.type === "choice" && controlFor(def.kind) === "switch";

/** A forced pick as a caption's word: its label, or nothing for a
 * switch turned on, which a caption calls "On". */
export const pickWord = (def: SettingDef, pick: Choice | undefined) =>
  pick &&
  isSwitch(def) &&
  def.kind.type === "choice" &&
  pick.id !== def.kind.off
    ? undefined
    : pick?.label;

/** A number setting's value, its default when unset or not a number.
 * Undefined for any other kind. The app sets it on its steps; one set by
 * hand off them is snapped when a seed reads it. */
export function numberOf(
  def: SettingDef,
  settings: Settings,
): number | undefined {
  if (def.kind.type !== "number") return undefined;
  const value = settings[def.id];
  return typeof value === "number" ? value : def.kind.default;
}

/** A goal setting's text, its default when unset or not text. Undefined
 * for any other kind. A seed checks it as it reads it. */
export function goalOf(
  def: SettingDef,
  settings: Settings,
): string | undefined {
  if (def.kind.type !== "goal") return undefined;
  const value = settings[def.id];
  return typeof value === "string" ? value : def.kind.default;
}

/** A starting inventory's words and counts, its default when unset. */
export function startOf(def: SettingDef, settings: Settings): StartInventory {
  const value = settings[def.id];
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return def.kind.type === "inventory" ? def.kind.default : {};
  }
  return Object.fromEntries(
    Object.entries(value).filter(
      (e): e is [string, number] => typeof e[1] === "number",
    ),
  );
}

/** Whether two starting inventories hold the same, in any order. */
export const sameStart = (a: StartInventory, b: StartInventory) =>
  sameEntries(a, b);

/** How many things a starting inventory holds, each word once. */
const held = (def: SettingDef, settings: Settings) =>
  Object.keys(startOf(def, settings)).length;

/** Whether a setting's own value differs from its default. */
export function isChanged(def: SettingDef, settings: Settings): boolean {
  if (def.kind.type === "choice") {
    return chosen(def, settings)?.id !== def.kind.default;
  }
  if (def.kind.type === "inventory") {
    return !sameStart(startOf(def, settings), def.kind.default);
  }
  if (def.kind.type === "number") {
    return numberOf(def, settings) !== def.kind.default;
  }
  if (def.kind.type === "goal") {
    return goalOf(def, settings) !== def.kind.default;
  }
  const value = settings[def.id];
  return typeof value === "boolean" && value !== def.kind.default;
}

/** A section's count for its header: how many of its toggles are on, or
 * with none, how many of its settings changed from their defaults. */
export function tally(
  defs: SettingDef[],
  settings: Settings,
  schema: SettingDef[],
): string {
  const toggles = defs.filter((d) => d.kind.type === "toggle");
  if (toggles.length === 0) {
    const changed = defs.filter((d) => isChanged(d, settings));
    return `${changed.length} changed`;
  }
  const on = toggles.filter((d) => isOn(d, settings, schema));
  return `${on.length} of ${toggles.length} on`;
}

/** New values by setting id. `undefined` puts a setting back to its
 * default. */
export type Patch = Record<
  string,
  boolean | number | string | StartInventory | undefined
>;

/** `settings` with `patch` applied. */
export function patched(settings: Settings, patch: Patch): Settings {
  const next: Settings = { ...settings };
  for (const [id, value] of Object.entries(patch)) {
    if (value === undefined) delete next[id];
    else next[id] = value;
  }
  return next;
}

/** A patch putting every one of `defs` back at its default. */
export const defaults = (defs: SettingDef[]): Patch =>
  Object.fromEntries(defs.map((d) => [d.id, undefined]));

/** A patch turning every toggle of `defs` on (or off), leaving out one
 * already there and one still forced on after it. So on, a parent in `defs`
 * stands in for its children, and off, they go with it. Empty when nothing
 * would change. */
export function setToggles(
  defs: SettingDef[],
  schema: SettingDef[],
  settings: Settings,
  on: boolean,
): Patch {
  const toggles = defs.filter((d) => d.kind.type === "toggle");
  const after = patched(
    settings,
    Object.fromEntries(toggles.map((d) => [d.id, on])),
  );
  return Object.fromEntries(
    toggles
      .filter(
        (d) => ownValue(d, settings) !== on && !forcedOn(d, after, schema),
      )
      .map((d) => [d.id, on]),
  );
}

/** `settings` with every option a choice's pick forces written in, and
 * each pick that waits put back to its choice's base. */
function withPicks(settings: Settings, schema: SettingDef[]): Settings {
  const out = patched(
    settings,
    Object.fromEntries(
      schema
        .flatMap((d) => chosen(d, settings)?.forces ?? [])
        .map((word) => {
          const [id, option] = word.split("=");
          return [id, option ?? true];
        }),
    ),
  );
  const waiting = schema.filter((d) => {
    const pick = chosen(d, out);
    return pick !== undefined && waits(pick, out, schema);
  });
  return patched(
    out,
    Object.fromEntries(waiting.map((d) => [d.id, played(d, out, schema)?.id])),
  );
}

/** Whether `settings` make a randomizer rather than a Vanilla+ game: one
 * that does so is off its default and doing something. The seed decides by
 * the same rule (`settings::randomized`). */
export function randomized(settings: Settings, schema: SettingDef[]): boolean {
  const picked = withPicks(settings, schema);
  return schema.some(
    (d) => d.randomizes && isChanged(d, picked) && !unmet(d, picked, schema),
  );
}

/** The setting forcing `def` on, if one is: its parent while that's on,
 * or a choice whose pick forces it, or forces one of its options. One
 * that's always on in a randomizer forces itself there. */
export function forcer(
  def: SettingDef,
  settings: Settings,
  schema: SettingDef[],
): SettingDef | undefined {
  const parent = schema.find((d) => d.id === def.parent);
  if (parent !== undefined && isOn(parent, settings, schema)) return parent;
  const forces = (word: string) =>
    word === def.id || word.startsWith(`${def.id}=`);
  const chooser = schema.find((d) => chosen(d, settings)?.forces.some(forces));
  if (chooser) return chooser;
  return def.always && randomized(settings, schema) ? def : undefined;
}

/** The settings a pick of `def` can force, whatever it's picked now: each
 * one named in any option's `forces`, in schema order. */
export function affects(def: SettingDef, schema: SettingDef[]): SettingDef[] {
  if (def.kind.type !== "choice") return [];
  const ids = new Set(
    def.kind.options.flatMap((o) => o.forces.map((w) => w.split("=")[0])),
  );
  return schema.filter((d) => ids.has(d.id));
}

/** The option of choice `def` another choice's pick forces, as `id=option`
 * in its `forces`, if one does. */
export function forcedPick(
  def: SettingDef,
  settings: Settings,
  schema: SettingDef[],
): Choice | undefined {
  if (def.kind.type !== "choice") return undefined;
  const prefix = `${def.id}=`;
  const word = schema
    .flatMap((d) => chosen(d, settings)?.forces ?? [])
    .find((w) => w.startsWith(prefix));
  const id = word?.slice(prefix.length);
  return def.kind.options.find((o) => o.id === id);
}

/** What a setting's needs name for a randomizer, whatever makes the game one
 * (`RANDOMIZER` in the seed's `settings/needs.rs`). */
export const RANDOMIZER = "randomizer";

/** Whether requirement `needs` holds: a toggle on, a choice at any pick
 * but `not` or at `is`, or the starting inventory holding a word. A
 * setting that itself waits meets nothing, so a price waits on its mode
 * and on the seller that mode needs. One naming no setting holds. */
function met(needs: Requires, settings: Settings, schema: SettingDef[]) {
  if (needs.id === RANDOMIZER) return randomized(settings, schema);
  const needed = schema.find((d) => d.id === needs.id);
  if (!needed) return true;
  if (unmet(needed, settings, schema)) return false;
  if (needs.holds !== null) {
    return (startOf(needed, settings)[needs.holds] ?? 0) > 0;
  }
  const pick = chosen(needed, settings)?.id;
  if (needs.not !== null) return pick !== needs.not;
  if (needs.is !== null) return pick === needs.is;
  return isOn(needed, settings, schema);
}

/** What `def` needs to do anything, while none of it is so: the first of
 * its two lists with nothing met. The list is its own, so a store selector gets the same objects each time. */
export function unmet(
  def: SettingDef,
  settings: Settings,
  schema: SettingDef[],
): Requires[] | undefined {
  return [def.also, def.requires].find((n) => short(n, settings, schema));
}

/** Whether `needs` asks for something and none of it is so. */
const short = (needs: Requires[], settings: Settings, schema: SettingDef[]) =>
  needs.length > 0 && !needs.some((r) => met(r, settings, schema));

/** Whether a choice's option does nothing yet: none of what it needs is
 * so. */
const waits = (pick: Choice, settings: Settings, schema: SettingDef[]) =>
  short(pick.requires, settings, schema);

/** The ids of choice `def`'s options that wait on another setting, spaced
 * apart: one string, so a store selector gets an equal one each time. */
export const waitingPicks = (
  def: SettingDef,
  settings: Settings,
  schema: SettingDef[],
): string =>
  def.kind.type === "choice"
    ? def.kind.options
        .filter((o) => waits(o, settings, schema))
        .map((o) => o.id)
        .join(" ")
    : "";

/** The option choice `def` plays as: the one picked, or its base while
 * that one waits. The seed decides by the same rule
 * (`settings::with_picks`). */
export function played(
  def: SettingDef,
  settings: Settings,
  schema: SettingDef[],
): Choice | undefined {
  const pick = chosen(def, settings);
  if (def.kind.type !== "choice" || !pick) return undefined;
  if (!waits(pick, settings, schema)) return pick;
  const base = def.kind.off ?? def.kind.default;
  return def.kind.options.find((o) => o.id === base);
}

/** Whether `def` hides rather than waits: unmet, and everything it needs
 * sits in its own section, so the row that would bring it back is in view.
 * A setting waiting on another section stays, its lock naming the way. */
export function tucked(
  def: SettingDef,
  settings: Settings,
  schema: SettingDef[],
): boolean {
  const needs = unmet(def, settings, schema);
  if (!needs) return false;
  return needs.every((n) => {
    const needed = schema.find((d) => d.id === n.id);
    return needed?.group === def.group && needed.section === def.section;
  });
}

/** Whether a setting is forced on: see {@link forcer}. */
export const forcedOn = (
  def: SettingDef,
  settings: Settings,
  schema: SettingDef[],
) => forcer(def, settings, schema) !== undefined;

/** The choices whose picks give start inventory words, each with them. */
export const startForcers = (schema: SettingDef[], settings: Settings) =>
  schema.flatMap((def) => {
    const words = chosen(def, settings)?.starts ?? [];
    return words.length > 0 ? [{ def, words }] : [];
  });

/** Each setting whose value gives items by its own path, not the start
 * inventory, with its name for the grid's lock ("Met Zelda", "Gerudo
 * Fortress: Freed", "Shuffle Lifting: Off") and the start words it gives.
 * Some only a randomizer gives. */
export const startGivers = (schema: SettingDef[], settings: Settings) => {
  const randomizer = randomized(settings, schema);
  return schema.flatMap((def) => {
    const pick = chosen(def, settings);
    const on = isOn(def, settings, schema);
    const value = def.kind.type === "toggle" ? (on ? "on" : "off") : pick?.id;
    const given = def.gives.find((g) => g.value === value);
    const shuffler = schema.find((d) => d.id === given?.unless);
    const shuffled = shuffler && isOn(shuffler, settings, schema);
    if (!given || shuffled || (given.randomizer && !randomizer)) return [];
    const toggled = on ? def.label : `${def.label}: Off`;
    const name = pick ? `${def.label}: ${pick.label}` : toggled;
    return [{ def, name, words: given.words }];
  });
};

/** `start` holding each of `words` at least once. */
export function withForced(
  start: StartInventory,
  words: string[],
): StartInventory {
  return Object.fromEntries([
    ...words.map((w) => [w, 1] as const),
    ...Object.entries(start),
  ]);
}

/** A setting that's on, in a summary's words: a toggle's label, or a
 * choice's label and its pick, or an inventory's and how much it holds. */
export interface Chip {
  id: string;
  label: string;
  /** A choice's pick, or how many things an inventory holds. */
  value?: string;
}

/** A chip as one phrase: "Label" or "Label: Pick". */
export const chipText = ({ label, value }: Chip) =>
  value === undefined ? label : `${label}: ${value}`;

/** The chip of a toggle that is on, a choice or number off its default,
 * or an inventory holding anything. A toggle its parent turns on has none: the
 * parent stands in. Nor does a setting whose needed toggle is off, since
 * it does nothing. */
function chipOf(
  def: SettingDef,
  settings: Settings,
  schema: SettingDef[],
): Chip | null {
  const { id, label } = def;
  if (unmet(def, settings, schema)) return null;
  if (def.kind.type === "choice") {
    // A forced pick has none: the choice forcing it stands in.
    if (forcedPick(def, settings, schema)) return null;
    const pick = played(def, settings, schema);
    return pick && pick.id !== def.kind.default
      ? { id, label, value: pick.label }
      : null;
  }
  if (def.kind.type === "inventory") {
    const n = held(def, settings);
    return n > 0 ? { id, label, value: count(n, "item") } : null;
  }
  if (def.kind.type === "number" || def.kind.type === "goal") {
    return isChanged(def, settings)
      ? { id, label, value: shown(def, settings, schema) }
      : null;
  }
  return isOn(def, settings, schema) && !forcedOn(def, settings, schema)
    ? { id, label }
    : null;
}

/** The chips of every setting in `defs` that's on. */
const chips = (defs: SettingDef[], settings: Settings, schema: SettingDef[]) =>
  defs.flatMap((d) => chipOf(d, settings, schema) ?? []);

/** The labels of every setting that's on (toggles that are on, choices off
 * their default, inventories holding anything), or how many when it's long.
 * A parent stands in for its children. */
export function summaryParts(
  schema: SettingDef[],
  settings: Settings,
): string[] {
  const on = chips(schema, settings, schema).map(chipText);
  if (on.length === 0) return ["Nothing extra"];
  return on.length > LISTED ? [`${on.length} settings on`] : on;
}

/** The labels of every setting that's on, as one line. */
export function summary(schema: SettingDef[], settings: Settings): string {
  return summaryParts(schema, settings).join(", ");
}

/** A chip marked against the settings it's compared with: `new` when they
 * lacked it or picked otherwise (`was` holds their pick), `gone` when they
 * had it and these don't. */
export interface MarkedChip extends Chip {
  mark?: "new" | "gone";
  was?: string;
  /** A setting at its default, listed with the ones that aren't. */
  quiet?: boolean;
}

/** The chips of `defs` under `settings`, each marked against `base`'s, in
 * schema order. A chip `base` had that a parent now stands in for isn't
 * gone. Without a base, nothing is marked. */
export function markedChips(
  defs: SettingDef[],
  schema: SettingDef[],
  settings: Settings,
  base: Settings | null,
): MarkedChip[] {
  return defs.flatMap((d): MarkedChip[] => {
    const now = chipOf(d, settings, schema);
    if (base === null) return now ? [now] : [];
    const then = chipOf(d, base, schema);
    if (now === null) {
      return then && !forcedOn(d, settings, schema)
        ? [{ ...then, mark: "gone" }]
        : [];
    }
    if (then === null) return [{ ...now, mark: "new" }];
    return shown(d, base, schema) === shown(d, settings, schema)
      ? [now]
      : [{ ...now, mark: "new", was: then.value }];
  });
}

/** The chips of `defs` as `markedChips` has them, with each setting that's
 * at its default listed too, quiet, in schema order. A setting that does
 * nothing, or that another forces, has none. */
export function allChips(
  defs: SettingDef[],
  schema: SettingDef[],
  settings: Settings,
  base: Settings | null,
): MarkedChip[] {
  const marked = new Map(
    markedChips(defs, schema, settings, base).map((c) => [c.id, c]),
  );
  return defs.flatMap((d): MarkedChip[] => {
    const chip = marked.get(d.id);
    if (chip) return [chip];
    const idle =
      unmet(d, settings, schema) ||
      forcedOn(d, settings, schema) ||
      forcedPick(d, settings, schema);
    return idle
      ? []
      : [
          {
            id: d.id,
            label: d.label,
            value: shown(d, settings, schema),
            quiet: true,
          },
        ];
  });
}

/** A setting's effective value as a word: a choice's label, a number, a
 * goal's text, or on/off. */
function shown(def: SettingDef, settings: Settings, schema: SettingDef[]) {
  if (def.kind.type === "choice") {
    const pick = played(def, settings, schema);
    if (controlFor(def.kind) === "switch") {
      return pick?.id === def.kind.off ? "off" : "on";
    }
    return pick?.label ?? "";
  }
  if (def.kind.type === "number") return String(numberOf(def, settings));
  if (def.kind.type === "goal") return goalOf(def, settings) ?? "";
  if (def.kind.type === "inventory") {
    const start = startOf(def, settings);
    const words = Object.entries(start).map(([w, n]) =>
      n === 1 ? w : `${w} ×${n}`,
    );
    return words.length > 0 ? words.join(", ") : "nothing";
  }
  return isOn(def, settings, schema) ? "on" : "off";
}

/** A setting that differs between two settings, as words. */
export interface Change {
  def: SettingDef;
  before: string;
  after: string;
}

/** Every setting that differs between `before` and `after`. A parent that
 * changed stands in for its children. */
export function settingsChanges(
  schema: SettingDef[],
  before: Settings,
  after: Settings,
): Change[] {
  return schema.flatMap((def) => {
    if (forcedOn(def, before, schema) !== forcedOn(def, after, schema)) {
      return [];
    }
    const a = shown(def, before, schema);
    const b = shown(def, after, schema);
    return a === b ? [] : [{ def, before: a, after: b }];
  });
}
