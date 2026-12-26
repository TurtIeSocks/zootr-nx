import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test, vi } from "vitest";
import { checkNote, REPORT_FORMS, reportUrl } from "@/lib/checks/report";
import { row } from "@/routes/checks/fixture";

vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));

/** The forms in `.github/ISSUE_TEMPLATE/`, beside this checkout's app. */
const TEMPLATES = join(
  import.meta.dirname,
  "..",
  "..",
  "..",
  "..",
  ".github",
  "ISSUE_TEMPLATE",
);

/** One of them, read from its file. */
const form = (name: string) => readFileSync(join(TEMPLATES, name), "utf8");

test("what the app saw fills its own field, never What happened", () => {
  const { url, copy } = reportUrl(
    { note: "It broke", known: "Check: Front left", kind: "check" },
    "Checks",
    "1.2",
  );
  const q = new URL(url).searchParams;
  expect(q.get("template")).toBe("check.yml");
  expect(q.get("title")).toBe("Check: Front left");
  expect(q.get("check")).toBe("Check: Front left");
  expect(q.get("what")).toBe("It broke");
  expect(q.get("version")).toBe("1.2");
  expect(q.get("page")).toBe("Checks");
  expect(copy).toBeUndefined();
});

test("the player's own words title the issue when the app knows nothing", () => {
  const q = new URL(
    reportUrl(
      { note: "The map won't follow Link", known: "", kind: "bug" },
      "Map",
      "1.2",
    ).url,
  ).searchParams;
  expect(q.get("template")).toBe("bug.yml");
  expect(q.get("title")).toBe("The map won't follow Link");
  expect(q.get("details")).toBe("");
});

test("a report too long for a link goes to the clipboard instead", () => {
  const known = "x".repeat(9000);
  const { url, copy } = reportUrl(
    { note: "It broke", known, kind: "crash" },
    "Play",
    "1.2",
  );
  expect(url.length).toBeLessThan(7500);
  expect(copy).toBe(known);
  expect(new URL(url).searchParams.get("error")).toContain("paste");
  expect(new URL(url).searchParams.get("what")).toBe("It broke");
});

test("a blank report still has a title", () => {
  expect(
    new URL(
      reportUrl({ note: "", known: "", kind: "bug" }, "Play", "1").url,
    ).searchParams.get("title"),
  ).toBe("Bug report");
});

test("every form the app opens exists, with the fields it fills", () => {
  for (const [kind, { template, field }] of Object.entries(REPORT_FORMS)) {
    const yml = form(template);
    expect(yml, kind).toContain(`id: ${field}`);
    expect(yml, kind).toContain("id: what");
    expect(yml, kind).toContain("id: version");
    expect(yml, kind).toContain("id: page");
  }
});

test("a check behind a boss not beaten yet names the boss and where it is", () => {
  const status = { needs: { items: ["Beat_FakeBoss"] } };
  const bowling = row("1", "Market", "Bombchu Bowling", { status });
  const steps = [
    {
      from: null,
      to: "Market",
      words: "Enter Market",
      met: true,
      items: [],
      reach: true,
      flag: null,
    },
    {
      from: null,
      to: null,
      words: "Beat King Dodongo (Dodongo's Cavern)",
      met: false,
      items: ["Beat_FakeBoss"],
      reach: false,
      flag: null,
    },
  ];
  const note = checkNote(bowling, { steps, ages: [], room: "Market" });
  expect(note).toContain("Status: Needs 1");
  expect(note).toContain(
    "Way: Enter Market; The check: Beat King Dodongo (Dodongo's Cavern) (lacking)",
  );
});
