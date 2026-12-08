import { vi } from "vitest";
import { type ToastItem, toasts } from "@/lib/toast";

/** Waits for a toast whose words hold `text`, and returns it. */
export const toasted = (text: string | RegExp): Promise<ToastItem> =>
  vi.waitFor(() => {
    const found = toasts().find((t) =>
      typeof text === "string" ? t.text.includes(text) : text.test(t.text),
    );
    if (!found) throw new Error(`No toast says ${text}`);
    return found;
  });
