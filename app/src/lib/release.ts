import DOMPurify from "dompurify";
import { marked } from "marked";

/** The repo whose releases the app watches. */
export const RELEASES_REPO = "TurtIeSocks/zootr-nx";

/** The tag of the rolling prerelease nightly.yml publishes every night. */
export const NIGHTLY_TAG = "nightly";

/** This version's `znx.apworld`, which the release attaches for hosts:
 * the nightly release's for a nightly, or the latest release's while the
 * version is unknown. */
export function apworldUrl(version: string | null, nightly = false) {
  const at = nightly
    ? `download/${NIGHTLY_TAG}`
    : version
      ? `download/v${version}`
      : "latest/download";
  return `https://github.com/${RELEASES_REPO}/releases/${at}/znx.apworld`;
}

/** The Archipelago setup guide, joining and hosting. */
export const AP_GUIDE_URL = `https://github.com/${RELEASES_REPO}/blob/main/ap/znx/docs/setup_en.md`;

/** A published release, as the update notice shows it. */
export interface Release {
  /** The tag less its `v`. */
  version: string;
  /** The release page. */
  url: string;
  /** The repo's CHANGELOG.md. */
  changelog: string;
  /** Markdown. Untrusted: render it only through {@link notesHtml}. */
  notes: string;
  /** ISO 8601, or "" when GitHub gave none. */
  published: string;
  /** The AP contract it carries an Archipelago game on under
   * (`AP_COMPAT`), or null for a release whose notes don't say. */
  apCompat: number | null;
}

/** A version's major.minor.patch and its prerelease identifiers. */
interface Parsed {
  core: number[];
  pre: string[];
}

const parse = (v: string): Parsed | undefined => {
  const m = /^v?(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?$/.exec(v.trim());
  return m
    ? { core: m.slice(1, 4).map(Number), pre: m[4]?.split(".") ?? [] }
    : undefined;
};

const numeric = (id: string) => /^\d+$/.test(id);

/** Semver's order of two prerelease identifiers: numbers by value, below
 * words, and words in ASCII order. Negative when `a` comes first. */
function compareId(a: string, b: string): number {
  if (numeric(a) && numeric(b)) return Number(a) - Number(b);
  if (numeric(a) !== numeric(b)) return numeric(a) ? -1 : 1;
  return a < b ? -1 : a > b ? 1 : 0;
}

/** Semver's order of two versions. Negative when `a` is older. A
 * prerelease is older than its release, and one that's a prefix of
 * another is older than it. */
function compare(a: Parsed, b: Parsed): number {
  const c = a.core.findIndex((n, k) => n !== b.core[k]);
  if (c >= 0) return (a.core[c] ?? 0) - (b.core[c] ?? 0);
  if (!a.pre.length || !b.pre.length) return b.pre.length - a.pre.length;
  const i = a.pre.findIndex((id, k) => id !== b.pre[k]);
  if (i < 0) return a.pre.length - b.pre.length;
  const [x, y] = [a.pre[i], b.pre[i]];
  return x === undefined ? -1 : y === undefined ? 1 : compareId(x, y);
}

/** Whether version `next` is newer than `current`, by semver, prereleases
 * included. A version that doesn't parse never is. */
export function newer(current: string, next: string): boolean {
  const [a, b] = [parse(current), parse(next)];
  return !!a && !!b && compare(b, a) > 0;
}

/** A "Full changelog: URL" line, as GitHub's generated notes end. */
const CHANGELOG_LINE = /^\s*\**full changelog\**:?\**\s*\S+\s*$/gim;

/** `md` without its "Full changelog" link line: the notice has a
 * Changelog button instead. */
export const stripChangelog = (md: string) =>
  md.replace(CHANGELOG_LINE, "").trim();

/** The hidden line a release's notes end with, naming its AP contract. */
const AP_COMPAT_LINE = /<!--\s*ap-compat:\s*(\d+)\s*-->/i;

/** The AP contract `md` names, or null when it names none. */
export function apCompatOf(md: string): number | null {
  const m = AP_COMPAT_LINE.exec(md);
  return m ? Number(m[1]) : null;
}

/** A release's version: its tag less the `v`, or the nightly's, whose tag
 * is just `nightly`, from the last word of its name
 * (`zootr-nx v0.21.0-nightly.20261130.800`). */
const versionOf = (tag: string, name: unknown) =>
  (tag === NIGHTLY_TAG && typeof name === "string"
    ? (name.trim().split(/\s+/).pop() ?? "")
    : tag
  ).replace(/^v/, "");

/** GitHub's release `r` of `repo` as the app shows it. Throws on
 * anything that isn't one. */
function toRelease(repo: string, r: unknown): Release {
  const o = r as Record<string, unknown> | null;
  if (typeof o?.tag_name !== "string" || typeof o?.html_url !== "string")
    throw new Error("Not a release");
  const body = typeof o.body === "string" ? o.body : "";
  return {
    version: versionOf(o.tag_name, o.name),
    url: o.html_url,
    changelog: `https://github.com/${repo}/blob/main/CHANGELOG.md`,
    notes: stripChangelog(body.replace(AP_COMPAT_LINE, "")),
    published: typeof o.published_at === "string" ? o.published_at : "",
    apCompat: apCompatOf(body),
  };
}

/** GitHub's answer at `path` of `repo`'s API, as JSON. Throws when it
 * fails. */
async function ask(repo: string, path: string): Promise<unknown> {
  const res = await fetch(`https://api.github.com/repos/${repo}/${path}`, {
    headers: { Accept: "application/vnd.github+json" },
  });
  if (!res.ok) throw new Error(`GitHub answered ${res.status}`);
  return res.json();
}

/** The latest published release of `repo`, or null when there's none or
 * the check fails. Drafts and prereleases never count, except for a
 * `nightly` build, which asks for the nightly release alone. */
export async function fetchLatest(
  repo: string,
  nightly = false,
): Promise<Release | null> {
  const path = nightly ? `releases/tags/${NIGHTLY_TAG}` : "releases/latest";
  try {
    return toRelease(repo, await ask(repo, path));
  } catch (e) {
    console.debug("Couldn't check for updates", e);
    return null;
  }
}

/** How many releases one page of the changelog holds. */
export const PAGE = 10;

/** One page of the changelog. */
export interface ReleasePage {
  /** Its published releases, newest first. */
  releases: Release[];
  /** Whether GitHub gave a full page, so an older one may follow. */
  more: boolean;
}

/** Page `page` (from 1) of `repo`'s releases. Drafts and prereleases are
 * left out, after `more` counts them. Throws when the request fails. */
export async function fetchReleases(
  repo: string,
  page: number,
): Promise<ReleasePage> {
  const list = await ask(repo, `releases?per_page=${PAGE}&page=${page}`);
  if (!Array.isArray(list)) throw new Error("Not a list of releases");
  return {
    releases: list
      .filter((r) => !r?.draft && !r?.prerelease)
      .map((r) => toRelease(repo, r)),
    more: list.length === PAGE,
  };
}

/** An ISO 8601 date, as "Nov 21, 2026". */
export const day = (iso: string) =>
  new Date(iso).toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
    year: "numeric",
  });

/** Release notes as safe HTML. PR titles land in generated notes, and the
 * webview can call every app command, so this is the only way release
 * text reaches the page. */
export const notesHtml = (md: string) =>
  DOMPurify.sanitize(marked.parse(md, { async: false }));
