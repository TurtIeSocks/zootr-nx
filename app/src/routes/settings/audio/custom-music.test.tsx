import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { MusicView, Pool, SongView, TrackView } from "@/bindings";
import { type FullConfig, full } from "@/lib/config";
import { Audio as AudioPane } from "@/routes/settings/audio/audio";
import { useConfig } from "@/stores/config";
import { useCustomSongs } from "@/stores/custom-songs";
import { useSeeds } from "@/stores/seeds";

const FOLDER = "/fake/music";
const OTHER = "/fake/more music";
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

const TOWN: SongView = {
  folder: FOLDER,
  path: "town/Fake Town.ogg",
  title: "Fake Town",
  pools: ["area"],
  ms: 42000,
  looping: true,
  loop_ms: 3000,
  donor: "custom:0badf00d",
};

const VIEW: MusicView = {
  songs: [TOWN],
  tracks: [track("custom:0badf00d", "Fake Town", { ms: 42000, custom: true })],
  left_out: [{ folder: FOLDER, path: "Tick.wav", why: "shorter than 0.25 s" }],
};

/** N64 music on: one N64 song beside the folder's. */
const WITH_N64: MusicView = {
  songs: [
    ...VIEW.songs,
    {
      folder: null,
      path: "N64/Fake Field",
      title: "N64: Fake Field",
      pools: ["area"],
      ms: 600000,
      looping: true,
      loop_ms: null,
      donor: "custom:f00dcafe",
    },
  ],
  tracks: [
    ...VIEW.tracks,
    track("custom:f00dcafe", "N64: Fake Field", { ms: 600000, custom: true }),
  ],
  left_out: [],
};

/** Two folders: the second's copy of the first's song left out. */
const TWO: MusicView = {
  songs: [
    ...VIEW.songs,
    {
      ...TOWN,
      folder: OTHER,
      path: "Fake Cave.wav",
      title: "Fake Cave",
      donor: "custom:cafe0001",
    },
  ],
  tracks: VIEW.tracks,
  left_out: [
    {
      folder: OTHER,
      path: "Copy.ogg",
      why: `the same song as town/Fake Town.ogg in ${FOLDER}`,
    },
  ],
};

const setConfig = vi.fn((_c: FullConfig) =>
  Promise.resolve({ status: "ok", data: [] }),
);
const customSongs = vi.fn(
  async (
    _folders: string[],
    _rom: string | null,
    _n64: boolean,
    _n64Pools: Record<string, Pool[]>,
  ) => ({ status: "ok", data: VIEW }),
);
const setSongPools = vi.fn(
  async (_folder: string, _path: string, _pools: Pool[]) => ({
    status: "ok",
    data: null,
  }),
);

vi.mock("@/bindings", () => ({
  commands: {
    audioCatalog: async () => CATALOG,
    setConfig: (c: FullConfig) => setConfig(c),
    customSongs: (
      f: string[],
      rom: string | null,
      n64: boolean,
      pools: Record<string, Pool[]>,
    ) => customSongs(f, rom, n64, pools),
    setSongPools: (f: string, p: string, pools: Pool[]) =>
      setSongPools(f, p, pools),
  },
}));

Element.prototype.hasPointerCapture = () => false;
Element.prototype.releasePointerCapture = () => {};
Element.prototype.scrollIntoView = () => {};

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  customSongs.mockImplementation(async () => ({ status: "ok", data: VIEW }));
  useCustomSongs.setState({ view: null, error: null });
});

function show(config: FullConfig) {
  useSeeds.setPath("status", { game: true, targets: [] });
  useConfig.setPath("config", config);
  render(<AudioPane />);
}

test("with no folder, Add folder shows and only the N64 switch's songs are read", async () => {
  show(full({}));
  await screen.findByText("Kokiri Forest");
  expect(screen.getByRole("button", { name: /Add folder/ })).toBeTruthy();
  expect(customSongs).toHaveBeenCalledWith([], null, false, {});
  expect(screen.queryByText("No songs in this folder.")).toBeNull();
});

test("a folder lists its songs, their pools and the files left out", async () => {
  show(full({ music: [FOLDER] }));
  expect(await screen.findByText("Fake Town")).toBeTruthy();
  expect(customSongs).toHaveBeenCalledWith([FOLDER], null, false, {});
  expect(screen.getByText(/loops from 0:03/)).toBeTruthy();
  expect(screen.getByText(/shorter than 0.25 s/)).toBeTruthy();
  const pools = screen.getByRole("combobox", { name: "Fake Town's pools" });
  expect(pools.textContent).toBe("Area");
  customSongs.mockClear();
  fireEvent.click(pools);
  fireEvent.click(
    await screen.findByRole("option", { name: "Area and Battle" }),
  );
  await waitFor(() =>
    expect(setSongPools).toHaveBeenCalledWith(FOLDER, "town/Fake Town.ogg", [
      "area",
      "battle",
    ]),
  );
  // The folder's list changed: the songs are read again.
  await waitFor(() =>
    expect(customSongs).toHaveBeenCalledWith([FOLDER], null, false, {}),
  );
});

test("each folder lists its own songs and left-outs, and one comes out", async () => {
  customSongs.mockImplementation(async () => ({ status: "ok", data: TWO }));
  show(full({ music: [FOLDER, OTHER] }));
  await screen.findByText("Fake Cave");
  expect(customSongs).toHaveBeenCalledWith([FOLDER, OTHER], null, false, {});
  expect(screen.getByText(FOLDER)).toBeTruthy();
  expect(screen.getByText(OTHER)).toBeTruthy();
  expect(screen.getByText(/the same song as town\/Fake Town.ogg/)).toBeTruthy();
  const removes = screen.getAllByRole("button", {
    name: "Remove this music folder",
  });
  expect(removes).toHaveLength(2);
  fireEvent.click(removes[0] as HTMLElement);
  await waitFor(() =>
    expect(setConfig.mock.lastCall?.[0].music).toEqual([OTHER]),
  );
});

test("a folder that can't be read says why under its row", async () => {
  customSongs.mockImplementation(async () => ({
    status: "ok",
    data: {
      songs: [],
      tracks: [],
      left_out: [{ folder: OTHER, path: "", why: "no folder here" }],
    },
  }));
  show(full({ music: [OTHER] }));
  expect(
    await screen.findByText(/This folder left out: no folder here/),
  ).toBeTruthy();
  expect(screen.getByText("No songs in this folder.")).toBeTruthy();
});

test("the N64 ROM reads the folders with it, and Clear drops it", async () => {
  show(full({ music: [FOLDER], n64_rom: ROM }));
  await screen.findByText("Fake Town");
  expect(customSongs).toHaveBeenCalledWith([FOLDER], ROM, false, {});
  expect(screen.getByText(ROM)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Clear the N64 ROM" }));
  await waitFor(() => expect(setConfig.mock.lastCall?.[0].n64_rom).toBeNull());
});

test("an N64 song shows in its pool's tab, its pools saved to the audio draft", async () => {
  customSongs.mockImplementation(async () => ({
    status: "ok",
    data: { ...WITH_N64, songs: WITH_N64.songs.slice(1) },
  }));
  show(full({ n64_rom: ROM, audio: { n64: true } }));
  await screen.findByText("N64: Fake Field");
  expect(customSongs).toHaveBeenCalledWith([], ROM, true, {});
  expect(screen.getByText("N64 songs")).toBeTruthy();
  fireEvent.click(
    screen.getByRole("combobox", { name: "N64: Fake Field's pools" }),
  );
  fireEvent.click(await screen.findByRole("option", { name: "Battle" }));
  await waitFor(() =>
    expect(setConfig.mock.lastCall?.[0].audio).toEqual({
      n64: true,
      n64_pools: { "N64/Fake Field": ["battle"] },
    }),
  );
  expect(setSongPools).not.toHaveBeenCalled();
});

test("with a folder, an N64 song shows in its tab, out of the folder's list", async () => {
  customSongs.mockImplementation(async () => ({
    status: "ok",
    data: WITH_N64,
  }));
  show(full({ music: [FOLDER], n64_rom: ROM, audio: { n64: true } }));
  await screen.findByText("N64: Fake Field");
  expect(screen.getAllByText("N64: Fake Field")).toHaveLength(1);
  expect(screen.queryByText("N64/Fake Field")).toBeNull();
});

test("the N64 songs' reason to be left out shows under the switch", async () => {
  const why =
    "an N64 sequence: pick your N64 ROM in Settings, Audio, to play it";
  customSongs.mockImplementation(async () => ({
    status: "ok",
    data: {
      songs: [],
      tracks: [],
      left_out: [{ folder: null, path: "N64", why }],
    },
  }));
  show(full({ audio: { n64: true } }));
  expect(await screen.findByText(new RegExp(why))).toBeTruthy();
});

test("the N64 music switch saves to the audio draft", async () => {
  show(full({ music: [FOLDER] }));
  await screen.findByText("Fake Town");
  fireEvent.click(screen.getByRole("switch", { name: /N64 music/ }));
  await waitFor(() =>
    expect(setConfig.mock.lastCall?.[0].audio).toEqual({ n64: true }),
  );
  await waitFor(() =>
    expect(customSongs).toHaveBeenLastCalledWith([FOLDER], null, true, {}),
  );
});

test("a pick offers the folders' songs, marked as custom", async () => {
  show(
    full({
      music: [FOLDER],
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
