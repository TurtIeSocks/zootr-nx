import { expect, test } from "vitest";
import { currentScope, runOf, scopeOf } from "@/lib/scope";
import { useRoute } from "@/stores/route";

test("no run is Global, and a run is its id", () => {
  expect(scopeOf(null)).toBe("Global");
  expect(scopeOf("ganon")).toEqual({ Run: "ganon" });
  expect(runOf("Global")).toBeNull();
  expect(runOf({ Run: "ganon" })).toBe("ganon");
});

test("the scope follows the route", () => {
  useRoute.setPath("run", "ganon");
  expect(currentScope()).toEqual({ Run: "ganon" });
  useRoute.setPath("run", null);
  expect(currentScope()).toBe("Global");
});
