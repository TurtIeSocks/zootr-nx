import { render } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import type { Got, Row } from "@/bindings";
import { CheckPin } from "@/features/map-view/check-pin";
import { iconUrl } from "@/features/tracker/icons";
import { row } from "@/routes/checks/fixture";
import { useItems } from "@/stores/items";
import { useUi } from "@/stores/ui";

const pin = (r: Row) =>
  render(
    <svg>
      <title>pin</title>
      <CheckPin row={r} x={0} z={0} r={1} picked={false} onPick={() => {}} />
    </svg>,
  ).container;

const ring = (r: Row) => pin(r).querySelector("[data-hint]");

/** A chest holding `got`, done unless `patch` says. */
const found = (got: Got | null, patch: Partial<Row> = {}) =>
  pin(
    row("1", "Kokiri Forest", "Chest", {
      checked: true,
      status: "done",
      got,
      spot: {
        ...row("1", "Kokiri Forest", "Chest").spot,
        kind: "chest",
        item_name: "Hookshot",
      },
      ...patch,
    }),
  );

/** The kind's icon: lucide's icons are outlines. */
const KIND = 'svg[fill="currentColor"]';

const hookshot: Got = {
  kind: "item",
  icon: "Item_FakeHookshot",
  glyph: "hookshot",
};

afterEach(() => {
  useItems.setState({ art: "fallback" });
  useUi.setState({ mapFound: true });
});

test("a pin the room hints at wears a purple ring", () => {
  const hint = { hash: "1", item: "Hookshot", player: "Zelda" };
  const hinted = ring(row("1", "Kokiri Forest", "Chest", { hint }));
  expect(hinted?.getAttribute("stroke")).toBe("var(--color-ap-ink)");
  expect(ring(row("2", "Kokiri Forest", "Chest"))).toBeNull();
});

test("a pin on a spot two checks share names both in its label", () => {
  const open = row("1", "Fake Hall", "Chest");
  const done = row("2", "Fake Hall", "Chest", {
    checked: true,
    status: "done",
  });
  const label = render(
    <svg>
      <title>pin</title>
      <CheckPin
        row={open}
        also={[done]}
        x={0}
        z={0}
        r={1}
        picked={false}
        onPick={() => {}}
      />
    </svg>,
  )
    .container.querySelector("[data-pin]")
    ?.getAttribute("aria-label");
  expect(label).toBe("Chest, unknown; Chest, Done");
});

test("a skipped pin turns gold, and still says what logic does", () => {
  const skipped = pin(
    row("1", "Fake Hall", "Chest", {
      mark: { kind: "Skipped" },
      status: "in_logic",
    }),
  ).querySelector("[data-pin]");
  expect(skipped?.getAttribute("class")).toContain("text-gold-ink");
  expect(skipped?.getAttribute("aria-label")).toBe("Chest, Skipped, Available");
});

test("a known pin wears a teal ring round its status's colour, until it's got", () => {
  const known = row("1", "Fake Hall", "Pot", {
    status: "in_logic",
    known: true,
  });
  const shown = pin(known);
  expect(shown.querySelector("[data-known]")).toBeTruthy();
  const mark = shown.querySelector("[data-pin]");
  expect(mark?.getAttribute("class")).toContain("text-info-ink");
  expect(mark?.getAttribute("aria-label")).toBe("Pot, Available, known");
  const got = pin({ ...known, checked: true });
  expect(got.querySelector("[data-known]")).toBeNull();
});

test("a done pin draws what Link found there, named in its label", () => {
  useItems.setState({ art: "game" });
  const pinned = found(hookshot);
  const image = pinned.querySelector("image");
  expect(image?.getAttribute("href")).toBe(iconUrl("Item_FakeHookshot"));
  // WebKit misdraws a foreignObject once the map's zoom scales it.
  expect(pinned.querySelector("foreignObject")).toBeNull();
  expect(pinned.querySelector(KIND)).toBeNull();
  const label = pinned.querySelector("[data-pin]")?.getAttribute("aria-label");
  expect(label).toBe("Chest, Done, found Hookshot");
});

test("a done pin draws the Items tab's glyph while game art is off", () => {
  const pinned = found(hookshot);
  expect(pinned.querySelector("image")).toBeNull();
  expect(pinned.querySelector("svg.lucide")).not.toBeNull();
  expect(pinned.querySelector(KIND)).toBeNull();
});

test("a trap draws a snowflake and another player's item the Archipelago mark", () => {
  expect(
    found({ kind: "trap" }).querySelector(".lucide-snowflake"),
  ).not.toBeNull();
  const ap = found({ kind: "elsewhere" }).querySelector(".lucide-globe");
  expect(ap?.getAttribute("class")).toContain("text-ap-ink");
});

test("a pin keeps its kind's icon unless done with art to show", () => {
  const kept = (pinned: HTMLElement) => {
    expect(pinned.querySelector(KIND)).not.toBeNull();
    expect(pinned.querySelector("image")).toBeNull();
    expect(
      pinned.querySelector("[data-pin]")?.getAttribute("aria-label"),
    ).not.toContain("found");
  };
  kept(found(hookshot, { checked: false, status: "in_logic" }));
  kept(found(null));
  useUi.setState({ mapFound: false });
  kept(found(hookshot));
});
