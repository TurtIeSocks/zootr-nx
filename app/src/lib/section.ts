import type { SettingDef } from "@/bindings";
import type { Settings } from "@/lib/config";
import {
  chosen,
  forcedOn,
  forcedPick,
  goalOf,
  isChanged,
  isOn,
  numberOf,
  ownValue,
  type Patch,
  patched,
  played,
  tucked,
  unmet,
  waits,
} from "@/lib/settings";

/** What a setting that isn't a toggle holds: an option's id, a number or a
 * goal's text. */
export type RowPick = string | number;

/** The last pick of each setting that was replaced, by the setting's id. */
export type LastPicks = Record<string, RowPick>;

/** What a section's All and None read. */
export interface Section {
  defs: SettingDef[];
  schema: SettingDef[];
  settings: Settings;
  picks: LastPicks;
}

/** What `def` holds, its default when unset. Undefined for a toggle or an
 * inventory. */
const pickOf = (def: SettingDef, settings: Settings): RowPick | undefined =>
  chosen(def, settings)?.id ?? numberOf(def, settings) ?? goalOf(def, settings);

/** Whether a patch changes nothing. */
const isEmpty = (patch: Patch) => Object.keys(patch).length === 0;

const isToggle = (def: SettingDef) => def.kind.type === "toggle";

/** Whether `def` does something other than its default now. One that waits
 * does nothing. */
function counts(def: SettingDef, settings: Settings, schema: SettingDef[]) {
  if (unmet(def, settings, schema)) return false;
  if (isToggle(def)) return isOn(def, settings, schema);
  if (def.kind.type !== "choice") return isChanged(def, settings);
  const pick =
    forcedPick(def, settings, schema) ?? played(def, settings, schema);
  return pick?.id !== def.kind.default;
}

/** Whether a section is a checklist, whose boxes neither hide nor grey. */
export const isChecklist = (defs: SettingDef[]) =>
  defs.every((d) => d.list && isToggle(d));

/** A section's count for its header: how many of the rows it shows are on,
 * or off their defaults, or of its boxes are checked. */
export function tally(
  defs: SettingDef[],
  settings: Settings,
  schema: SettingDef[],
): string {
  const boxes = isChecklist(defs);
  const shown = boxes ? defs : defs.filter((d) => !tucked(d, settings, schema));
  const on = shown.filter((d) => (boxes ? isOn : counts)(d, settings, schema));
  return `${on.length} of ${shown.length} on`;
}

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
  const toggles = defs.filter(isToggle);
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

/** The section's rows All and None may set: those that show, and that no
 * other pick holds. */
const rows = ({ defs, schema }: Section, now: Settings) =>
  defs.filter(
    (d) =>
      !isToggle(d) && !tucked(d, now, schema) && !forcedPick(d, now, schema),
  );

/** Whether `def` could be set to `pick` and do something with it. */
function fits(
  def: SettingDef,
  pick: RowPick,
  now: Settings,
  schema: SettingDef[],
): boolean {
  const { kind } = def;
  switch (kind.type) {
    case "choice": {
      const option = kind.options.find((o) => o.id === pick);
      return option !== undefined && !waits(option, now, schema);
    }
    case "number":
      return typeof pick === "number" && pick >= kind.min && pick <= kind.max;
    case "goal":
      return typeof pick === "string";
    default:
      return false;
  }
}

/** The pick a row takes next under `now`, or nothing to leave it. */
type Take = (def: SettingDef, now: Settings) => RowPick | undefined;

/** All's ways to set a row of `section`. */
function takes({ schema, picks }: Section) {
  const ours: Take = (d, now) => {
    const pick = d.all as RowPick | null;
    return pick !== null &&
      pickOf(d, now) !== pick &&
      fits(d, pick, now, schema)
      ? pick
      : undefined;
  };
  const last: Take = (d, now) => {
    const pick = picks[d.id];
    return pick !== undefined &&
      pick !== d.all &&
      pick !== pickOf(d, now) &&
      fits(d, pick, now, schema)
      ? pick
      : undefined;
  };
  const unset =
    (take: Take): Take =>
    (d, now) =>
      isChanged(d, now) ? undefined : take(d, now);
  return {
    /** Ours, over the player's own pick. */
    ours,
    /** The player's last pick, over ours. */
    back: ((d, now) =>
      pickOf(d, now) === d.all ? last(d, now) : undefined) as Take,
    /** The player's last pick, else ours, for a row at its default. */
    fill: [unset(last), unset(ours)],
  };
}

/** The step of All the section's other rows are at: filling those at their
 * defaults, else, with nothing left to turn on (`filled`), swapping the
 * player's picks for ours, else swapping back. Empty when none would change
 * a row. A row whose default is our pick is filled with the rest, and never
 * the reason to. */
function step(section: Section, now: Settings, filled: boolean): Take[] {
  const { ours, back, fill } = takes(section);
  const shown = rows(section, now);
  const some = (among: SettingDef[], take: Take) =>
    among.some((d) => take(d, now) !== undefined);
  const empty = shown.filter((d) => pickOf(d, now) !== d.all);
  if (fill.some((take) => some(empty, take))) return fill;
  if (!filled) return [];
  return [ours, back].filter((take) => some(shown, take)).slice(0, 1);
}

/** What a section's All sets: its toggles on, and the {@link step} its
 * other rows are at. */
export function allPatch(section: Section): Patch {
  const { defs, schema, settings } = section;
  const patch = setToggles(defs, schema, settings, true);
  let now = patched(settings, patch);
  const take = step(section, now, isEmpty(patch));
  // One row at a time: a pick can bring back a row, or an option of one,
  // that waited on it.
  for (;;) {
    const next = take
      .flatMap((t) => rows(section, now).map((d) => [d.id, t(d, now)] as const))
      .find(([, pick]) => pick !== undefined);
    if (!next) return patch;
    const [id, pick] = next;
    patch[id] = pick;
    now = patched(now, { [id]: pick });
  }
}

/** Whether All would change anything, without working out what. */
export const wouldAll = (section: Section): boolean =>
  !isEmpty(setToggles(section.defs, section.schema, section.settings, true)) ||
  step(section, section.settings, true).length > 0;

/** Whether None would change anything. */
export const wouldNone = (section: Section): boolean =>
  !isEmpty(nonePatch(section));

/** What a section's None sets: its toggles off, and its other rows back to
 * their defaults, a number's being its vanilla value. */
export function nonePatch(section: Section): Patch {
  const { defs, schema, settings } = section;
  const back = Object.fromEntries(
    rows(section, settings)
      .filter((d) => isChanged(d, settings))
      .map((d) => [d.id, undefined]),
  );
  const off = setToggles(defs, schema, patched(settings, back), false);
  return { ...back, ...off };
}

/** `picks` with each pick `patch` replaces in `before`, but one at its
 * default or at ours, which All brings back by itself. The same object
 * while there is none. */
export function keptPicks(
  picks: LastPicks,
  schema: SettingDef[],
  before: Settings,
  patch: Patch,
): LastPicks {
  const after = patched(before, patch);
  const gone = schema.flatMap((d) => {
    const pick = d.id in patch ? pickOf(d, before) : undefined;
    return pick === undefined ||
      pick === d.all ||
      pick === pickOf(d, after) ||
      !isChanged(d, before)
      ? []
      : [[d.id, pick] as const];
  });
  return gone.length > 0 ? { ...picks, ...Object.fromEntries(gone) } : picks;
}
