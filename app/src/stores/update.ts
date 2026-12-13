import type { Update as Installable } from "@tauri-apps/plugin-updater";
import { create } from "zustand";
import { dotPath } from "zustand-dot";
import { commands } from "@/bindings";
import { fetchLatest, newer, RELEASES_REPO, type Release } from "@/lib/release";
import { init as initConfig, useConfig } from "@/stores/config";
import { once } from "@/stores/once";
import { useUi } from "@/stores/ui";

/** Bytes downloaded so far, and the total when the server gave one. */
export interface Progress {
  done: number;
  total: number | null;
}

/** The update notice's state. Not saved: each launch checks again. */
interface Update {
  /** A release newer than this build, or null. */
  latest: Release | null;
  /** This build's version, once read. */
  current: string | null;
  /** The commit a source build came from, `*` when dirty. Empty without git. */
  commit: string;
  /** A tagged release, which offers the install. Any other build is a
   * source build: it shows its commit and only hears of a release. */
  release: boolean;
  /** A nightly build, which hears only of newer nightlies. */
  nightly: boolean;
  /** When GitHub last answered a check, in milliseconds, or null before. */
  checked: number | null;
  /** The version the updater was asked about, or null while nothing
   * shows an install. */
  offered: string | null;
  /** The updater's handle once it can install `offered`, else null. */
  installable: Installable | null;
  /** How far the install's download is, or null while none runs. */
  progress: Progress | null;
  /** Why the card's install failed, or null. */
  error: string | null;
}

export const useUpdate = create<Update>()(
  dotPath(
    (): Update => ({
      latest: null,
      current: null,
      commit: "",
      release: true,
      nightly: false,
      checked: null,
      offered: null,
      installable: null,
      progress: null,
      error: null,
    }),
  ),
);

/** This build as an issue names it: its version, plus the commit for a
 * source build, whose version is only the last release's. */
export function buildLabel(): string {
  const { current, commit, release } = useUpdate.getState();
  if (!current) return "unknown";
  return release || !commit ? current : `${current} (source, ${commit})`;
}

/** This build's label, read first in a window whose stores never
 * started, like a pop out's. */
export async function buildLabelNow(): Promise<string> {
  if (!useUpdate.getState().current) await readBuild();
  return buildLabel();
}

/** How often to check again after launch. */
const EVERY = 6 * 60 * 60 * 1000;

/** The repo to check: `VITE_UPDATE_REPO` when set, else the real one,
 * except in dev, which checks nothing. */
export function repo(): string | null {
  const env = import.meta.env.VITE_UPDATE_REPO;
  if (env) return env;
  return import.meta.env.DEV ? null : RELEASES_REPO;
}

/** The repo a check you ask for goes to: `VITE_UPDATE_REPO` when set,
 * else the real one, in dev too. */
export const askedRepo = () =>
  import.meta.env.VITE_UPDATE_REPO || RELEASES_REPO;

/** What a check you asked for found. */
export type Checked = "newer" | "current" | "failed";

/** `latest` when it's newer than this build, else null. */
function newerOnly(latest: Release | null): Release | null {
  const { current } = useUpdate.getState();
  return latest && current && newer(current, latest.version) ? latest : null;
}

/** Asks GitHub for the latest release now, even with checks off. A newer
 * one shows in the sidebar, even one skipped before. */
export async function checkNow(): Promise<Checked> {
  const found = await fetchLatest(askedRepo(), useUpdate.getState().nightly);
  if (!found) return "failed";
  useUpdate.setPath("checked", Date.now());
  const latest = newerOnly(found);
  if (!latest) return "current";
  useUi.setPath("update.skipped", null);
  useUpdate.setPath("latest", latest);
  return "newer";
}

/** Counts the checks begun, so only the newest one's answer lands. */
let checks = 0;

/** Asks GitHub for the latest release, unless checks are off. */
async function check() {
  const asked = ++checks;
  const from = repo();
  if (!from || useConfig.getState().config.no_update_check) {
    useUpdate.setPath("latest", null);
    return;
  }
  const latest = await fetchLatest(from, useUpdate.getState().nightly);
  if (asked !== checks) return;
  useUpdate.setPath("latest", newerOnly(latest));
  if (latest) useUpdate.setPath("checked", Date.now());
}

/** Reads what this build is into the store. */
async function readBuild() {
  try {
    const { version, commit, release, nightly } = await commands.buildInfo();
    useUpdate.setState({ current: version, commit, release, nightly });
  } catch (e) {
    console.debug("Couldn't read the version", e);
  }
}

/** Reads what this build is, which the sidebar always shows, then checks
 * once the config is read, every 6 hours and whenever the switch flips. */
const started = once(async () => {
  await readBuild();
  await initConfig();
  await check();
  const timer = setInterval(() => void check(), EVERY);
  const off = useConfig.subscribePath(
    "config.no_update_check",
    () => void check(),
  );
  return () => {
    clearInterval(timer);
    off();
  };
});

export const { init, stop } = started;

/** Hides the notice until a release newer than `version`. */
export const skip = (version: string) =>
  useUi.setPath("update.skipped", version);
