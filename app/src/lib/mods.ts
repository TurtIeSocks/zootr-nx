import type { Listing, ModNote, Overlay } from "@/bindings";

/** A mod's name: its folder's, the one above `romfs` when picked there. */
export function modName(path: string): string {
  const parts = path.split(/[\\/]+/).filter(Boolean);
  const last = parts.pop() ?? path;
  return last === "romfs" ? (parts.pop() ?? last) : last;
}

/** The last part of a file's path, split on either slash. */
export const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;

/** The on mods, top first, as one string: what previews draw with.
 * Empty with none. */
export const onMods = (mods: Overlay[]) =>
  mods
    .filter((m) => m.on)
    .map((m) => m.path)
    .join("\n");

/** A short tag for `on` ({@link onMods}), or null for none. */
export function modsTag(on: string): string | null {
  if (!on) return null;
  let hash = 5381;
  for (const c of on) hash = ((hash * 33) ^ c.charCodeAt(0)) >>> 0;
  return hash.toString(36);
}

/** What a mod shares with the mods above it. */
export interface Overlap {
  /** How many of its files an on mod above it also has. */
  count: number;
  /** The highest on mod among them, which wins. */
  winner: string;
  /** Those files. */
  files: string[];
}

/** For each mod, the files it shares with the on mods above it, or null
 * for none. An off mod, or one not listed yet, shares nothing. */
export function overlaps(
  mods: Overlay[],
  listings: Record<string, Listing | null | undefined>,
): (Overlap | null)[] {
  return mods.map((mod, i) => {
    const mine = listings[mod.path]?.files;
    if (!mod.on || !mine) return null;
    const above = mods
      .slice(0, i)
      .filter((m) => m.on)
      .map((m) => ({ path: m.path, files: new Set(listings[m.path]?.files) }));
    const shared = mine.filter((f) => above.some((a) => a.files.has(f)));
    if (shared.length === 0) return null;
    const winner = above.find((a) => shared.some((f) => a.files.has(f)));
    return {
      count: shared.length,
      winner: modName(winner?.path ?? ""),
      files: shared,
    };
  });
}

/** What a mod's files change, named for the game's top folders. */
export type Kind =
  | "models"
  | "textures"
  | "animations"
  | "sounds"
  | "text"
  | "interface"
  | "packs"
  | "other";

/** Each kind in its fixed order, with its top folder and its words for
 * one and for many. */
export const KINDS: [Kind, string | null, string, string][] = [
  ["models", "Model", "model", "models"],
  ["textures", "Tex", "texture", "textures"],
  ["animations", "AnimationEvent", "animation", "animations"],
  ["sounds", "Sound", "sound", "sounds"],
  ["text", "Mals", "text", "text"],
  ["interface", "UI", "interface", "interface"],
  ["packs", "Pack", "pack", "packs"],
  ["other", null, "other", "other"],
];

/** A kind and how many files a mod has of it. */
export interface KindCount {
  kind: Kind;
  count: number;
}

/** How many of `files` fall under each kind's top folder, the most first
 * (ties in the kinds' order). A kind with none is left out. */
export function kindsOf(files: string[]): KindCount[] {
  const folders = new Map(KINDS.map(([kind, folder]) => [folder, kind]));
  const counts = new Map<Kind, number>();
  for (const file of files) {
    const kind = folders.get(file.split("/")[0] ?? "") ?? "other";
    counts.set(kind, (counts.get(kind) ?? 0) + 1);
  }
  return KINDS.flatMap(([kind]) => {
    const count = counts.get(kind);
    return count ? [{ kind, count }] : [];
  }).sort((a, b) => b.count - a.count);
}

/** A kind's word after its count: "model" for one, "models" for many. */
export function kindWords({ kind, count }: KindCount): string {
  const [, , one, many] = KINDS.find((k) => k[0] === kind) ?? [];
  return count === 1 ? (one ?? kind) : (many ?? kind);
}

/** `path` with the home folder as `~`. */
export const tilde = (path: string) =>
  path.replace(/^(\/Users\/|\/home\/)[^/]+|^[A-Za-z]:\\Users\\[^\\]+/, "~");

/** The text-line notes of the last seed about mod `name`: each its words,
 * without the mod's name, and the lines it counts. */
export function textLines(
  notes: ModNote[],
  name: string,
): { line: string; pieces: string[] }[] {
  return notes
    .filter((n) => n.kind === "line" && n.name === name)
    .map((n) => ({
      line: n.line.replace(`${name}: `, ""),
      pieces: n.pieces,
    }));
}

/** What a mod's folder held when last listed: its files, `null` once
 * it's gone, or why it couldn't be read. */
export type Listed = Listing | null | { error: string };

/** A listing's files, unless it's gone or failed. */
export const filesOf = (l: Listed | undefined) =>
  l && "files" in l ? l : l === null ? null : undefined;
