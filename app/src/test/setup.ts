import { afterEach, vi } from "vitest";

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

// Imported when first needed, so the stores take a test file's mock of
// `@/bindings` rather than the real one.
afterEach(async () => {
  const { resetStores } = await import("@/stores/reset");
  resetStores();
});
