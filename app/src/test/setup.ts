import { configure, getConfig } from "@testing-library/react";
import { afterEach, vi } from "vitest";

// A render that lands while `findBy` or `waitFor` waits is committed outside
// `act`, so React subscribes its components to their stores in an effect the
// scheduler runs later. Under load a click right after the wait could beat
// it, changing a store nothing listened to yet. One scheduler turn after
// each wait lets those effects run first.
const wait = getConfig().asyncWrapper;
configure({
  asyncWrapper: (cb) =>
    wait(async () => {
      const result = await cb();
      await new Promise((resolve) => setImmediate(resolve));
      return result;
    }),
});

// jsdom has no webview to drop files on. A test that drops one mocks this
// itself.
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: () => Promise.resolve(() => {}),
  }),
}));

// jsdom has none, and a Radix slider measures its thumb with one. It never
// fires here, which is what the components that guard for it already do.
globalThis.ResizeObserver = class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;

// Radix Select reaches for pointer capture and scrolling, which jsdom lacks.
Element.prototype.hasPointerCapture = () => false;
Element.prototype.releasePointerCapture = () => {};
Element.prototype.scrollIntoView = () => {};

// Imported when first needed, so the stores take a test file's mock of
// `@/bindings` rather than the real one.
afterEach(async () => {
  const { resetStores } = await import("@/stores/reset");
  resetStores();
});
