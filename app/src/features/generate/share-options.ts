import {
  Bug,
  ClipboardCopy,
  FileText,
  Hash,
  Package,
  Save,
  Settings2,
} from "lucide-react";
import { commands, type Export, type RunRow } from "@/bindings";
import type { SplitOption } from "@/components/split-button";
import { call, message } from "@/lib/api";
import { askSavePath, type FileKind, TEXT, ZIP } from "@/lib/save-file";
import { toast } from "@/lib/toast";
import { pageNow } from "@/stores/report";
import { type ShareTo, useUi } from "@/stores/ui";

/** Every way to share a run, in the order the menu lists them. */
export const SHARE_ORDER: ShareTo[] = [
  "string",
  "seed",
  "settings",
  "everything",
  "mod",
  "save",
  "spoiler",
];

/** Puts `text` on the clipboard and says `done`. */
async function copy(text: string, done: string) {
  await navigator.clipboard.writeText(text);
  toast.success(done);
}

/** Saves a zip or text of run `row` where the player asks: `name` comes
 * from the backend, `write` writes it. A cancelled dialog saves nothing. */
async function saveFile(
  name: Promise<string>,
  kind: FileKind,
  write: (path: string) => Promise<unknown>,
  done: string,
) {
  const path = await askSavePath(await name, kind);
  if (!path) return;
  await write(path);
  toast.success(done);
}

/** The ways to save a file of the run: what it is, its file kind and
 * its words. */
const FILES: Record<Export, { kind: FileKind; done: string }> = {
  Mod: { kind: ZIP, done: "Mod saved" },
  Save: { kind: ZIP, done: "Save saved" },
  Spoiler: { kind: TEXT, done: "Spoiler saved" },
};

/** Every way to share run `row`, by name, and the one the Share button
 * leads with: the one used last. Each does its work and says so in a toast,
 * or what went wrong. */
export function useShareOptions(row: RunRow) {
  const [leadTo, setLead] = useUi.usePath("share.lead");

  const { id } = row.run;
  const seed = row.seed;
  const noSeed = !seed && "No seed yet";
  const option = (
    to: ShareTo,
    icon: SplitOption["icon"],
    label: string,
    line: string,
    why: SplitOption["why"],
    work: () => Promise<unknown>,
  ): SplitOption => ({
    icon,
    label,
    line,
    why,
    act: () => {
      setLead(to);
      work().catch((e) => toast.error(message(e)));
    },
  });
  const file = (what: Export) => () =>
    saveFile(
      call(commands.exportName(id, what)),
      FILES[what].kind,
      (path) => call(commands.exportSave(id, what, path)),
      FILES[what].done,
    );
  const options: Record<ShareTo, SplitOption> = {
    string: option(
      "string",
      ClipboardCopy,
      "Share string",
      "Copies settings and seed",
      noSeed,
      () => copy(seed?.share ?? "", "Share string copied"),
    ),
    seed: option("seed", Hash, "Seed", "Copies the seed number", noSeed, () =>
      copy(seed?.seed ?? "", "Seed copied"),
    ),
    settings: option(
      "settings",
      Settings2,
      "Settings",
      "Copies a share string with no seed: pasting it draws a new one",
      noSeed,
      async () =>
        copy(
          await call(commands.shareWithoutSeed(seed?.share ?? "")),
          "Settings copied",
        ),
    ),
    everything: option(
      "everything",
      Bug,
      "Everything",
      "Saves the report zip: settings, spoiler, logs and save",
      false,
      () =>
        saveFile(
          commands.reportName(id),
          ZIP,
          (path) => call(commands.reportSave(path, pageNow(), "", id)),
          "Report saved",
        ),
    ),
    mod: option(
      "mod",
      Package,
      "Mod",
      "Saves the installed mod as a zip",
      noSeed,
      file("Mod"),
    ),
    save: option(
      "save",
      Save,
      "Save",
      "Saves the run's save as a zip",
      row.state !== "started" && "Not played yet",
      file("Save"),
    ),
    spoiler: option(
      "spoiler",
      FileText,
      "Spoiler",
      "Saves the spoiler log",
      noSeed,
      file("Spoiler"),
    ),
  };

  return { options, lead: options[leadTo] };
}
