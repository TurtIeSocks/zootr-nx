import { act, cleanup, render, screen } from "@testing-library/react";
import { use } from "react";
import { afterEach, expect, test } from "vitest";
import { RecentsContext, SetRecentsContext } from "./color-picker.recents";
import { Recents } from "./recents";

afterEach(cleanup);

/** How often what only commits a color drew, and the setter it got. */
const drawn = { commit: 0 };
let commit: (c: string) => void = () => {};

/** Stands for the picker: reads the setter alone. */
function Committer() {
  const setRecents = use(SetRecentsContext);

  drawn.commit++;
  commit = (c) => setRecents((prev) => [c, ...prev]);

  return null;
}

/** Stands for the recents row: reads the list. */
function Row() {
  return <p>{use(RecentsContext).join(",")}</p>;
}

test("committing a recent draws the row that shows it, not what only commits", () => {
  render(
    <Recents>
      <Committer />
      <Row />
    </Recents>,
  );
  const before = drawn.commit;
  expect(before).toBeGreaterThan(0);
  act(() => commit("#fff"));
  expect(screen.getByText("#fff")).toBeTruthy();
  expect(drawn.commit - before).toBe(0);
});
