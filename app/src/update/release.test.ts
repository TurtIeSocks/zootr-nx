import { afterEach, describe, expect, it, vi } from "vitest";
import {
  apworldUrl,
  fetchLatest,
  fetchReleases,
  newer,
  notesHtml,
  PAGE,
  stripChangelog,
} from "@/update/release";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("newer", () => {
  it.each([
    ["0.1.0", "0.2.0", true],
    ["0.9.0", "0.10.0", true],
    ["1.2.3", "1.2.3", false],
    ["0.2.0", "0.1.9", false],
    ["0.1.0", "v0.1.1", true],
    ["0.1.0", "v0.2.0-beta", true],
    ["0.1.0", "latest", false],
    ["0.1.0", "0.1.0-", false],
    // Nightlies: by date, then time, and a release outranks its own.
    ["0.21.0-nightly.20261130.800", "0.21.0-nightly.20261201.800", true],
    ["0.21.0-nightly.20261130.800", "0.21.0-nightly.20261130.1435", true],
    ["0.21.0-nightly.20261201.800", "0.21.0-nightly.20261130.800", false],
    ["0.21.0-nightly.20261130.800", "0.21.0", true],
    ["0.21.0", "0.21.0-nightly.20261201.800", false],
    ["0.21.0-nightly.20261130.800", "0.21.1-nightly.20261201.800", true],
    // Semver's other rules: a prefix ranks first, numbers before words.
    ["0.1.0-nightly", "0.1.0-nightly.1", true],
    ["0.1.0-nightly.1", "0.1.0-nightly", false],
    ["0.1.0-1", "0.1.0-beta", true],
    ["0.1.0-alpha", "0.1.0-beta", true],
  ])("%s then %s: %s", (current, next, is) => {
    expect(newer(current, next)).toBe(is);
  });
});

describe("notesHtml", () => {
  it("keeps headings, lists and links", () => {
    const html = notesHtml(
      "## What's Changed\n\n* feat: marks in [#12](https://github.com/o/r/pull/12)",
    );
    expect(html).toContain("<h2>What's Changed</h2>");
    expect(html).toContain("<li>");
    expect(html).toContain('href="https://github.com/o/r/pull/12"');
  });

  it("strips script, handlers and javascript links", () => {
    const html = notesHtml(
      '* <img src=x onerror="alert(1)"> by @x\n\n<script>alert(1)</script>\n\n[click](javascript:alert(1))',
    );
    expect(html).not.toContain("onerror");
    expect(html).not.toContain("<script");
    expect(html).not.toContain("javascript:");
  });
});

describe("stripChangelog", () => {
  it("drops the link line in either spelling", () => {
    const tail = "https://github.com/o/r/compare/v0.1.0...v0.2.0";
    expect(stripChangelog(`- a fix\n\nFull changelog: ${tail}`)).toBe(
      "- a fix",
    );
    expect(stripChangelog(`- a fix\n\n**Full Changelog**: ${tail}\n`)).toBe(
      "- a fix",
    );
  });

  it("keeps a line that only mentions the changelog", () => {
    const md = "- the full changelog moved to CHANGELOG.md";
    expect(stripChangelog(md)).toBe(md);
  });
});

describe("fetchLatest", () => {
  const answer = (res: unknown) =>
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(res));
  const quiet = () => vi.spyOn(console, "debug").mockImplementation(() => {});

  it("maps the release", async () => {
    answer({
      ok: true,
      json: async () => ({
        tag_name: "v0.2.0",
        html_url: "https://github.com/o/r/releases/tag/v0.2.0",
        body: "notes",
        published_at: "2026-11-14T00:00:00Z",
      }),
    });
    expect(await fetchLatest("o/r")).toEqual({
      version: "0.2.0",
      url: "https://github.com/o/r/releases/tag/v0.2.0",
      changelog: "https://github.com/o/r/blob/main/CHANGELOG.md",
      notes: "notes",
      published: "2026-11-14T00:00:00Z",
      apCompat: null,
    });
    expect(fetch).toHaveBeenCalledWith(
      "https://api.github.com/repos/o/r/releases/latest",
      expect.anything(),
    );
  });

  it("reads a nightly's version from its name, asking for the nightly release", async () => {
    answer({
      ok: true,
      json: async () => ({
        tag_name: "nightly",
        name: "zootr-nx v0.21.0-nightly.20261130.800",
        html_url: "https://github.com/o/r/releases/tag/nightly",
      }),
    });
    expect((await fetchLatest("o/r", true))?.version).toBe(
      "0.21.0-nightly.20261130.800",
    );
    expect(fetch).toHaveBeenCalledWith(
      "https://api.github.com/repos/o/r/releases/tags/nightly",
      expect.anything(),
    );
  });

  it("reads the AP contract from the notes and hides its line", async () => {
    answer({
      ok: true,
      json: async () => ({
        tag_name: "v0.2.0",
        html_url: "https://github.com/o/r/releases/tag/v0.2.0",
        body: "notes\n\n<!-- ap-compat: 3 -->\n",
      }),
    });
    const release = await fetchLatest("o/r");
    expect(release?.apCompat).toBe(3);
    expect(release?.notes).toBe("notes");
  });

  it("gives null for a 404", async () => {
    quiet();
    answer({ ok: false, status: 404, json: async () => ({}) });
    expect(await fetchLatest("o/r")).toBeNull();
  });

  it("gives null when offline", async () => {
    quiet();
    vi.stubGlobal("fetch", vi.fn().mockRejectedValue(new TypeError("offline")));
    expect(await fetchLatest("o/r")).toBeNull();
  });

  it("gives null for a body that isn't a release", async () => {
    quiet();
    answer({ ok: true, json: async () => ({ message: "rate limited" }) });
    expect(await fetchLatest("o/r")).toBeNull();
  });
});

describe("fetchReleases", () => {
  const tag = (t: string, more: object = {}) => ({
    tag_name: t,
    html_url: `https://github.com/o/r/releases/tag/${t}`,
    ...more,
  });

  it("asks for one page and leaves out drafts and prereleases", async () => {
    const list = [
      tag("v0.3.0", { draft: true }),
      tag("v0.2.1", { prerelease: true }),
      tag("v0.2.0"),
      tag("v0.1.0"),
    ];
    vi.stubGlobal(
      "fetch",
      vi.fn().mockResolvedValue({ ok: true, json: async () => list }),
    );
    const got = await fetchReleases("o/r", 2);
    expect(got.releases.map((r) => r.version)).toEqual(["0.2.0", "0.1.0"]);
    // A short page is the last, whatever it held.
    expect(got.more).toBe(false);
    expect(fetch).toHaveBeenCalledWith(
      `https://api.github.com/repos/o/r/releases?per_page=${PAGE}&page=2`,
      expect.anything(),
    );
  });

  it("throws when GitHub refuses", async () => {
    vi.stubGlobal(
      "fetch",
      vi
        .fn()
        .mockResolvedValue({ ok: false, status: 403, json: async () => ({}) }),
    );
    await expect(fetchReleases("o/r", 1)).rejects.toThrow("403");
  });
});

describe("apworldUrl", () => {
  const at = "https://github.com/TurtIeSocks/zootr-nx/releases";
  it("points at this version's release, the nightly's, or the latest", () => {
    expect(apworldUrl("0.20.0")).toBe(`${at}/download/v0.20.0/znx.apworld`);
    expect(apworldUrl("0.21.0-nightly.20261130.800", true)).toBe(
      `${at}/download/nightly/znx.apworld`,
    );
    expect(apworldUrl(null)).toBe(`${at}/latest/download/znx.apworld`);
  });
});
