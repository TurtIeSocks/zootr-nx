import { cleanup, render } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { full } from "@/lib/config";
import { ScopeContext, scopeOf } from "@/lib/scope";
import { useRunDrift } from "@/routes/play/run-drift";
import { useConfig } from "@/stores/config";
import { fullDraft, useRunDrafts } from "@/stores/draft";
import { runRow, summary, toggleDef } from "@/test/fixtures";

afterEach(cleanup);

const row = runRow(
  { id: "fake-run" },
  { state: "ready", seed: summary({ settings: {}, colors: {}, place: {} }) },
);

/** Shows how many settings `row` changed since its seed. */
// biome-ignore lint/style/useComponentExportOnlyModules: a test file never hot reloads
function Count() {
  return <span>{useRunDrift(row).changes.length}</span>;
}

test("a run's drift reads its own draft, whatever scope is around it", () => {
  useConfig.setPath("schema", [toggleDef("x")]);
  useConfig.setPath("config", full({}));
  useRunDrafts.setState({
    drafts: { "fake-run": fullDraft({ settings: { x: true } }) },
  });
  // Home: the Continue card in Global beside the row menu in the run's
  // scope. They used to measure from two configs and loop.
  const { container } = render(
    <>
      <Count />
      <ScopeContext.Provider value={scopeOf("fake-run")}>
        <Count />
      </ScopeContext.Provider>
    </>,
  );
  expect(container.textContent).toBe("11");
});
