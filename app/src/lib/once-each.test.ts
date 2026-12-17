import { expect, test, vi } from "vitest";
import { onceEach } from "@/lib/once-each";

test("a key is read once, and again after its read fails", async () => {
  const read = vi
    .fn<(key: string) => Promise<number>>()
    .mockRejectedValueOnce(new Error("no dump"))
    .mockResolvedValue(1);
  const load = onceEach(read);
  await expect(load("a")).rejects.toThrow("no dump");
  expect(await load("a")).toBe(1);
  expect(await load("a")).toBe(1);
  expect(read).toHaveBeenCalledTimes(2);
});
