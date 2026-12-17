import type { Choice, SettingDef } from "@/bindings";
import type { Settings } from "@/lib/config";
import { forcedPick, forcer, type Patch, patched, unmet } from "@/lib/settings";

/** The groups the roll covers: logic and shuffles. Time savers, comfort
 * settings, the starting grid and tricks are left alone. */
export const ROLLED_GROUPS: readonly string[] = ["Logic & Access", "Shuffles"];

/** What a roll builds for: a seed of our own, or an Archipelago slot,
 * which only carries the settings its world offers. */
export type Target = "seed" | "archipelago";

/** What a roll reads. */
export interface RollInput {
  schema: SettingDef[];
  settings: Settings;
  /** A number in [0, 1), like `Math.random`. A test fixes it. */
  random: () => number;
  target: Target;
  /** The app shows experimental settings (developer tools on). */
  experimental: boolean;
}

/** Whether the roll covers `def` at all, whatever the draft holds. */
export function rolled(
  def: SettingDef,
  { target, experimental }: Pick<RollInput, "target" | "experimental">,
): boolean {
  if (!ROLLED_GROUPS.includes(def.group)) return false;
  if (def.experimental && !experimental) return false;
  if (def.kind.type === "inventory") return false;
  return target === "seed" || def.archipelago.ap === "offered";
}

/** `defs` with each setting after the ones it waits on, its parent and
 * the choices whose picks force it. A cycle falls back to schema order. */
function ordered(defs: SettingDef[]): SettingDef[] {
  const ids = new Set(defs.map((d) => d.id));
  const before = new Map<string, Set<string>>(
    defs.map((d) => [
      d.id,
      new Set(
        [d.parent, ...[...d.requires, ...d.also].map((r) => r.id)].filter(
          (id): id is string => id !== null && id !== d.id && ids.has(id),
        ),
      ),
    ]),
  );
  for (const d of defs) {
    if (d.kind.type !== "choice") continue;
    for (const o of d.kind.options) {
      for (const word of o.forces) {
        const id = word.split("=")[0] ?? "";
        if (id !== d.id) before.get(id)?.add(d.id);
      }
    }
  }
  const out: SettingDef[] = [];
  const done = new Set<string>();
  let rest = defs;
  while (rest.length > 0) {
    const ready = rest.filter((d) =>
      [...(before.get(d.id) ?? [])].every((id) => done.has(id)),
    );
    const next = ready.length > 0 ? ready : rest.slice(0, 1);
    for (const d of next) done.add(d.id);
    out.push(...next);
    rest = rest.filter((d) => !done.has(d.id));
  }
  return out;
}

/** The options of a choice the target carries. */
const offered = (options: Choice[], target: Target) =>
  target === "seed"
    ? options
    : options.filter((o) => o.archipelago.ap === "offered");

/** One random pick of `n`. */
const pick = (n: number, random: () => number) =>
  Math.min(n - 1, Math.floor(random() * n));

/** A new value for `def`, or undefined for "leave it". A value at the
 * setting's default comes back as `null`, which the patch stores unset. */
function roll(
  def: SettingDef,
  { random, target }: RollInput,
): boolean | number | string | null | undefined {
  const { kind } = def;
  if (kind.type === "toggle") {
    const on = random() < 0.5;
    return on === kind.default ? null : on;
  }
  if (kind.type === "choice") {
    const options = offered(kind.options, target);
    if (options.length === 0) return undefined;
    const id = options[pick(options.length, random)]?.id;
    return id === kind.default ? null : id;
  }
  if (kind.type === "number") {
    const steps = Math.floor((kind.max - kind.min) / kind.step) + 1;
    const value = kind.min + pick(steps, random) * kind.step;
    return value === kind.default ? null : value;
  }
  return undefined;
}

/** The patch a roll makes: logic and shuffle settings at random values.
 * A setting waiting on one that's off, or that something forces, isn't
 * rolled. After the rolls, one still waiting is put back to its default,
 * so the draft holds no inert pick. In an Archipelago draft, only
 * settings the world offers are touched. */
export function rollPatch(input: RollInput): Patch {
  const { schema, settings } = input;
  const mine = schema.filter((d) => rolled(d, input));
  const patch: Patch = {};
  const now = () => patched(settings, patch);
  for (const def of ordered(mine)) {
    const here = now();
    if (unmet(def, here, schema)) continue;
    if (forcer(def, here, schema) || forcedPick(def, here, schema)) continue;
    const value = roll(def, input);
    if (value === undefined) continue;
    patch[def.id] = value === null ? undefined : value;
  }
  const end = now();
  for (const def of mine) {
    if (unmet(def, end, schema)) patch[def.id] = undefined;
  }
  return patch;
}

/** `settings` after a roll. */
export const rollSettings = (input: RollInput): Settings =>
  patched(input.settings, rollPatch(input));

/** The patch putting `settings` back as they were, for the ids `patch`
 * touched. */
export const undoPatch = (settings: Settings, patch: Patch): Patch =>
  Object.fromEntries(
    Object.keys(patch).map((id) => [id, settings[id] as Patch[string]]),
  );
