import { expect, test, vi } from "vitest";
import type { Config } from "@/bindings";
import { full } from "@/lib/config";
import { useConfig } from "@/stores/config";
import { changeDraft } from "@/stores/draft";
import { useRoute } from "@/stores/route";
import { toggleDef } from "@/test/fixtures";

/** Each save waits here until the test lets it finish. */
const saves: { config: Config; finish: () => void }[] = [];

vi.mock("@/bindings", () => ({
  commands: {
    setConfig: (config: Config) =>
      new Promise((resolve) =>
        saves.push({
          config,
          finish: () => resolve({ status: "ok", data: [] }),
        }),
      ),
  },
}));

test("a second change made while the first saves keeps the first", async () => {
  useConfig.setPath("config", full({}));
  const first = changeDraft({ a: true });
  const second = changeDraft({ b: true });
  await vi.waitFor(() => expect(saves).toHaveLength(1));
  saves[0]?.finish();
  await vi.waitFor(() => expect(saves).toHaveLength(2));
  saves[1]?.finish();
  await Promise.all([first, second]);
  expect(saves[1]?.config.settings).toEqual({ a: true, b: true });
  expect(useConfig.getState().config.settings).toEqual({ a: true, b: true });
});

test("a saved section whose panel is gone opens the first panel", () => {
  const def = (id: string, group: string) => toggleDef(id, { group });
  useRoute.setPath("section", "Hints");
  useConfig.setPath("schema", [def("a", "General"), def("b", "Cutscenes")]);
  expect(useRoute.getState().section).toBe("General");
  // A panel that's still there, or an app pane, stays.
  useRoute.setPath("section", "Cutscenes");
  useConfig.setPath("schema", [def("a", "General"), def("b", "Cutscenes")]);
  expect(useRoute.getState().section).toBe("Cutscenes");
  useRoute.setPath("section", "targets");
  useConfig.setPath("schema", [def("c", "General")]);
  expect(useRoute.getState().section).toBe("targets");
  // The Test Setup page is gone, so a route saved on it opens the first.
  useRoute.setPath("section", "test");
  useConfig.setPath("schema", [def("c", "General"), def("d", "Cutscenes")]);
  expect(useRoute.getState().section).toBe("General");
});

test("a panel whose settings are all experimental waits for developer tools", () => {
  const names = () => useConfig.getState().groups.map((g) => g.name);
  const tools = (dev_tools: boolean) =>
    useConfig.setPath("config", full({ dev_tools }));
  useConfig.setPath("loaded", false);
  tools(false);
  useRoute.setPath("section", "Foes");
  useConfig.setPath("schema", [
    toggleDef("a", { group: "General" }),
    toggleDef("b", { group: "Mixed", experimental: true }),
    toggleDef("c", { group: "Mixed" }),
    toggleDef("d", { group: "Foes", experimental: true }),
  ]);
  expect(names()).toEqual(["General", "Mixed"]);
  // The page saved on it waits for the config to say.
  expect(useRoute.getState().section).toBe("Foes");
  tools(true);
  useConfig.setPath("loaded", true);
  expect(names()).toEqual(["General", "Mixed", "Foes"]);
  expect(useRoute.getState().section).toBe("Foes");
  tools(false);
  expect(names()).toEqual(["General", "Mixed"]);
  expect(useRoute.getState().section).toBe("General");
});
