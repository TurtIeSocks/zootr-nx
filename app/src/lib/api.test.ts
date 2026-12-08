import { expect, test, vi } from "vitest";
import { CommandError, call, errorParts } from "@/lib/api";
import { toast } from "@/lib/toast";

const appLogWrite = vi.fn((..._: unknown[]) => Promise.resolve());
vi.mock("@/bindings", () => ({
  commands: { appLogWrite: (...args: unknown[]) => appLogWrite(...args) },
}));

test("an error splits at its first blank line into words and details", () => {
  expect(errorParts("Choose the game\n\nopening a.nup: bad\n\nmore")).toEqual({
    said: "Choose the game",
    details: "opening a.nup: bad\n\nmore",
  });
  expect(errorParts("opening a.nup: bad")).toEqual({
    said: "opening a.nup: bad",
  });
});

test("a command failure throws a CommandError, and a toast leaves its log alone", async () => {
  const failure = await call(
    Promise.resolve({ status: "error" as const, error: "No dump" }),
  ).catch((e: unknown) => e);
  expect(failure).toBeInstanceOf(CommandError);
  expect((failure as Error).message).toBe("No dump");
  toast.error(failure);
  expect(appLogWrite).not.toHaveBeenCalled();
  toast.clear();
});

test("any other error is written to the app log by its toast", () => {
  toast.error(new Error("Lost the window"));
  expect(appLogWrite).toHaveBeenCalledExactlyOnceWith(
    "error",
    "Lost the window",
    null,
  );
  toast.clear();
});
