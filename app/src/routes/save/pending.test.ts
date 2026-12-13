import { act, renderHook } from "@testing-library/react";
import { expect, test } from "vitest";
import { usePendingCount } from "@/lib/save/tabs";
import { useUi } from "@/stores/ui";

test("the pending count, which dots the Save Editor, follows staged edits", () => {
  const count = renderHook(() => usePendingCount());
  expect(count.result.current).toBe(0);
  act(() => useUi.setPath("save.changes", 2));
  expect(count.result.current).toBe(2);
  act(() => useUi.setPath("save.changes", 0));
  expect(count.result.current).toBe(0);
});
