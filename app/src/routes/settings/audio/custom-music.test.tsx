import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { FolderView, Pool, TrackView } from "@/bindings";
import { type FullConfig, full } from "@/lib/config";
import { Audio as AudioPane } from "@/routes/settings/audio/audio";
import { useConfig } from "@/stores/config";
import { useCustomSongs } from "@/stores/custom-songs";
import { useSeeds } from "@/stores/seeds";

const FOLDER = "/fake/music";
const ROM = "/fake/oot.z64";

const track = (
  id: string,
  label: string,
  more: Partial<TrackView> = {},
): TrackView => ({
  id,
  label,
  pool: "area",
  band: 0,
  band_label: "-",
  ms: 60000,
  looping: true,
  song: true,
  gives_none: null,
  custom: false,
  ...more,
});

const CATALOG = [track("kokiri-forest", "Kokiri Forest")];

const VIEW: FolderView = {
  songs: [
    {
      path: "town/Fake Town.ogg",
      title: "Fake Town",
      pools: ["area"],
      ms: 42000,
      looping: true,
      loop_ms: 3000,
      donor: "custom:0badf00d",
      n64: false,
    },
  ],
  tracks: [track("custom:0badf00d", "Fake Town", { ms: 42000, custom: true })],
  left_out: [{ path: "Tick.wav", why: "shorter than 0.25 s" }],
};

/** The folder with N64 music on: one N64 song beside its own. */
const WITH_N64: FolderView = {
  songs: [
    ...VIEW.songs,
    {
      path: "N64/Fake Field",
      title: "N64: Fake Field",
      pools: ["area"],
      ms: 600000,
      looping: true,
      loop_ms: null,
      donor: "custom:f00dcafe",
      n64: true,
    },
  ],
  tracks: [
    ...VIEW.tracks,
    track("custom:f00dcafe", "N64: Fake Field", { ms: 600000, custom: true }),
  ],
  left_out: [],
};

const setConfig = vi.fn((_c: FullConfig) =>
  Promise.resolve({ status: "ok", data: [] }),
);
const customSongs = vi.fn(
  async (_folder: string | null, _rom: string | null, _n64: boolean) => ({
    status: "ok",
    data: VIEW,
  }),
);
const setSongPools = vi.fn(
  async (
    _folder: string,
    _path: string,
    pools: Pool[],
    _rom: string | null,
    _n64: boolean,
  ) => ({
    status: "ok",
    data: { ...VIEW, songs: [{ ...VIEW.songs[0], pools }] },
  }),
);

vi.mock("@/bindings", () => ({
  commands: {
    audioCatalog: async () => CATALOG,
    setConfig: (c: FullConfig) => setConfig(c),
    customSongs: (f: string | null, rom: string | null, n64: boolean) =>
      customSongs(f, rom, n64),
    setSongPools: (
      f: string,
      p: string,
      pools: Pool[],
      rom: string | null,
      n64: boolean,
    ) => setSongPools(f, p, pools, rom, n64),
  },
}));

Element.prototype.hasPointerCapture = () => false;
Element.prototype.releasePointerCapture = () => {};
Element.prototype.scrollIntoView = () => {};

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  customSongs.mockImplementation(async () => ({ status: "ok", data: VIEW }));
  useCustomSongs.setState({ folders: {}, errors: {} });
});

function show(config: FullConfig) {
  useSeeds.setPath("status", { game: true, targets: [] });
  useConfig.setPath("config", config);
  render(<AudioPane />);
}

test("with no folder, nothing is read", async () => {
  show(full({}));
  await screen.findByText("Kokiri Forest");
  expect(screen.getByRole("button", { name: /Choose folder/ })).toBeTruthy();
  expect(customSongs).not.toHaveBeenCalled();
});

test("a folder lists its songs, their pools and the files left out", async () => {
  show(full({ music: FOLDER }));
  expect(await screen.findByText("Fake Town")).toBeTruthy();
  expect(customSongs).toHaveBeenCalledWith(FOLDER, null, false);
  expect(screen.getByText(/loops from 0:03/)).toBeTruthy();
  expect(screen.getByText(/shorter than 0.25 s/)).toBeTruthy();
  const pools = screen.getByRole("combobox", { name: "Fake Town's pools" });
  expect(pools.textContent).toBe("Area");
  fireEvent.click(pools);
  fireEvent.click(
    await screen.findByRole("option", { name: "Area and Battle" }),
  );
  await waitFor(() =>
    expect(setSongPools).toHaveBeenCalledWith(
      FOLDER,
      "town/Fake Town.ogg",
      ["area", "battle"],
      null,
      false,
    ),
  );
});

test("the N64 ROM reads the folder with it, and Clear drops it", async () => {
  show(full({ music: FOLDER, n64_rom: ROM }));
  await screen.findByText("Fake Town");
  expect(customSongs).toHaveBeenCalledWith(FOLDER, ROM, false);
  expect(screen.getByText(ROM)).toBeTruthy();
  const pools = screen.getByRole("combobox", { name: "Fake Town's pools" });
  fireEvent.click(pools);
  fireEvent.click(await screen.findByRole("option", { name: "Battle" }));
  await waitFor(() =>
    expect(setSongPools).toHaveBeenCalledWith(
      FOLDER,
      "town/Fake Town.ogg",
      ["battle"],
      ROM,
      false,
    ),
  );
  fireEvent.click(screen.getByRole("button", { name: "Clear the N64 ROM" }));
  await waitFor(() => expect(setConfig.mock.lastCall?.[0].n64_rom).toBeNull());
});

test("N64 songs show in their pool's tab, with no pools menu without a folder", async () => {
  customSongs.mockImplementation(async () => ({
    status: "ok",
    data: { ...WITH_N64, songs: WITH_N64.songs.slice(1) },
  }));
  show(full({ n64_rom: ROM, audio: { n64: true } }));
  await screen.findByText("N64: Fake Field");
  expect(customSongs).toHaveBeenCalledWith(null, ROM, true);
  expect(screen.getByText("N64 songs")).toBeTruthy();
  expect(
    screen.queryByRole("combobox", { name: /Fake Field's pools/ }),
  ).toBeNull();
  expect(screen.queryByText("No songs in this folder.")).toBeNull();
});

test("with a folder, an N64 song keeps its pools menu in its tab, out of the folder's list", async () => {
  customSongs.mockImplementation(async () => ({
    status: "ok",
    data: WITH_N64,
  }));
  show(full({ music: FOLDER, n64_rom: ROM, audio: { n64: true } }));
  await screen.findByText("N64: Fake Field");
  expect(screen.getAllByText("N64: Fake Field")).toHaveLength(1);
  expect(screen.queryByText("N64/Fake Field")).toBeNull();
  fireEvent.click(
    screen.getByRole("combobox", { name: "N64: Fake Field's pools" }),
  );
  fireEvent.click(await screen.findByRole("option", { name: "Battle" }));
  await waitFor(() =>
    expect(setSongPools).toHaveBeenCalledWith(
      FOLDER,
      "N64/Fake Field",
      ["battle"],
      ROM,
      true,
    ),
  );
});

test("the N64 music switch saves to the audio draft", async () => {
  show(full({ music: FOLDER }));
  await screen.findByText("Fake Town");
  fireEvent.click(screen.getByRole("switch", { name: /N64 music/ }));
  await waitFor(() =>
    expect(setConfig.mock.lastCall?.[0].audio).toEqual({ n64: true }),
  );
  await waitFor(() =>
    expect(customSongs).toHaveBeenLastCalledWith(FOLDER, null, true),
  );
});

test("Clear drops the folder from the draft", async () => {
  show(full({ music: FOLDER }));
  await screen.findByText("Fake Town");
  fireEvent.click(
    screen.getByRole("button", { name: "Clear the custom music folder" }),
  );
  await waitFor(() => expect(setConfig.mock.lastCall?.[0].music).toBeNull());
});

test("a pick offers the folder's songs, marked as custom", async () => {
  show(
    full({
      music: FOLDER,
      audio: { tracks: { "kokiri-forest": "custom:0badf00d" } },
    }),
  );
  // The row's length is the custom song's.
  const lengths = await screen.findAllByText("0:42 loop");
  expect(lengths.some((e) => e.tagName === "CODE")).toBe(true);
  fireEvent.click(
    screen.getByRole("combobox", { name: "Kokiri Forest's song" }),
  );
  const option = await screen.findByRole("option", { name: /Fake Town/ });
  expect(option.textContent).toContain("custom");
});
