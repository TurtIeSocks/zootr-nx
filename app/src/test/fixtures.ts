import type { Playthrough, RunRow, SettingDef, Summary } from "@/bindings";

/** A History entry: an empty seed, changed by `patch`. */
export const summary = (patch: Partial<Summary> = {}): Summary => ({
  id: 1,
  time: 0,
  seed: "42",
  icons: [],
  share: "",
  settings: {},
  label: {},
  chests: 0,
  changed: 0,
  kept: null,
  test: false,
  plando: false,
  ap_slot: null,
  ap_server: null,
  death_link: false,
  ap_compat: null,
  release: "1.1.1",
  colors: {},
  audio: {},
  season: "vanilla",
  christmas_lights: false,
  place: {},
  exclude: [],
  starred: false,
  rescues: [],
  custom_files: [],
  goals: [],
  ...patch,
});

/** A toggle setting `id`, off by default and labelled `id`, changed by
 * `patch`. */
export const toggleDef = (
  id: string,
  patch: Partial<SettingDef> = {},
): SettingDef => ({
  id,
  group: "g",
  label: id,
  description: "",
  kind: { type: "toggle", default: false },
  parent: null,
  requires: [],
  also: [],
  section: "Fake section",
  section_about: "Fake about",
  list: false,
  gives: [],
  randomizes: false,
  rolled: false,
  always: false,
  archipelago: { ap: "offered" },
  experimental: false,
  all: null,
  ...patch,
});

/** A playthrough as the list shows it: `FakeRun`, new, on `FakeTarget`,
 * its fields changed by `run` and the row's by `patch`. */
export const runRow = (
  run: Partial<Playthrough> = {},
  patch: Partial<RunRow> = {},
): RunRow => ({
  run: {
    id: "fake-run",
    name: "FakeRun",
    note: "",
    created: 0,
    target: "FakeTarget",
    kind: { type: "standard" },
    seed: null,
    started: null,
    played: null,
    save: "/fake/save",
    ...run,
  },
  state: "new",
  seed: null,
  ...patch,
});
