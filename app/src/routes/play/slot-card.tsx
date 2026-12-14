import { open as pickFile, save as pickSave } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Check, Download, FileUp, FolderOpen } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { commands, type RunRow } from "@/bindings";
import { InlineError } from "@/components/callout";
import { CardHeader } from "@/components/card";
import { linkClass } from "@/components/styles";
import { TipButton } from "@/components/tip-button";
import { GenerateSteps, useApznxDrop } from "@/features/generate";
import { call, message } from "@/lib/api";
import { fileName } from "@/lib/mods";
import { AP_GUIDE_URL, apworldUrl } from "@/lib/release";
import { useCopied } from "@/lib/use-copied";
import { ApworldError } from "@/routes/play/apworld-error";
import { replaceSlotFile } from "@/stores/runs";
import { useSeeds } from "@/stores/seeds";
import { useShell } from "@/stores/shell";
import { useUpdate } from "@/stores/update";

/** The slot of an Archipelago run that hasn't started: the `.apznx` it
 * builds from, which a drop or Browse replaces, and its steps below. */
export function SlotCard({ row }: { row: RunRow }) {
  // The apworld's error goes with the card.
  useEffect(
    () => () => useShell.setPath("play.play.apworldError", undefined),
    [],
  );

  return (
    <section className="rounded-lg border border-line bg-surface shadow-xs">
      <CardHeader
        title="Slot"
        help="ap-slot"
        action={
          <span className="flex items-center gap-2 text-ink-faint text-xs">
            For hosts:
            <SaveApworld />
          </span>
        }
      />
      <div className="flex flex-col gap-3 px-4 pb-4">
        <SlotDrop row={row} />
        <GenerateSteps ap run={row.run.id} />
        <p className="text-[12.5px] text-ink-muted leading-[17px]">
          Your host sends your .apznx and the room's server.{" "}
          <button
            type="button"
            className={linkClass}
            onClick={() => void openUrl(AP_GUIDE_URL)}
          >
            Setup Guide
          </button>
        </p>
        <ApworldError />
      </div>
    </section>
  );
}

/** The slot's drop zone and what came of the last file given it: a turned
 * away drop's reason, and why a file couldn't replace the slot. Subscribes
 * to whether a seed is being made, which turns drops away. */
function SlotDrop({ row }: { row: RunRow }) {
  const busy = useSeeds((s) => s.busy);

  const [error, setError] = useState<string>();
  // A drop turned away shows its reason while it still holds.
  const [refused, setRefused] = useState(false);

  const file = row.run.kind.type === "ap" ? row.run.kind.file : "";
  const slot = row.seed?.ap_slot;

  const why = busy ? "A seed is already being made" : "";

  if (refused && !why) setRefused(false);
  const open = (path: string) => {
    setRefused(!!why);
    if (why) return;
    replaceSlotFile(row, path).then(
      () => setError(undefined),
      (e: unknown) => setError(message(e)),
    );
  };
  const browse = async () => {
    const path = await pickFile({
      filters: [{ name: "Archipelago seed", extensions: ["apznx"] }],
    });
    if (path) open(path);
  };

  return (
    <>
      <DropZone onDrop={open}>
        <span className="grid size-10 place-items-center rounded-md bg-surface text-ink-muted shadow-[var(--shadow-xs),0_0_0_1px_var(--line)] [&_svg]:size-5">
          <FileUp />
        </span>
        <div className="min-w-0 flex-1">
          <p className="truncate font-medium text-sm">
            {file ? fileName(file) : "Drop a slot's .apznx here"}
          </p>
          <p className="mt-0.5 text-[12.5px] text-ink-muted leading-[17px]">
            {file
              ? "Drop another .apznx here to replace it. "
              : `${row.run.name}'s slot file wasn't kept. `}
            It brings its own settings.
            {slot && ` Installed now: ${slot}.`}
          </p>
        </div>
        <TipButton
          label="Browse…"
          tip={why || "Pick your slot's .apznx"}
          variant="secondary"
          size="default"
          disabled={!!why}
          onClick={browse}
        >
          <FolderOpen />
          Browse…
        </TipButton>
      </DropZone>
      {refused && why && (
        <InlineError error={`The file wasn't opened. ${why}`} />
      )}
      <InlineError error={error} />
    </>
  );
}

/** Props for {@link DropZone}. */
interface DropZoneProps {
  /** Gets a `.apznx` dropped on the window. */
  onDrop: (path: string) => void;
  children: ReactNode;
}

/** The slot's dashed box, lit while a `.apznx` is dragged over the window.
 * The drop's listener is set up once: it calls the latest `onDrop`. */
function DropZone({ onDrop, children }: DropZoneProps) {
  const over = useApznxDrop(onDrop);

  return (
    <div
      data-over={over}
      className="flex items-center gap-4 rounded-md border-[1.5px] border-control-border border-dashed bg-surface-sunken p-4 transition-colors duration-(--duration-fast) data-[over=true]:border-focus data-[over=true]:border-solid data-[over=true]:bg-primary-soft"
    >
      {children}
    </div>
  );
}

/** The Slot header's corner button: the host's apworld, which only a host
 * needs. A release build saves its own copy, so it always matches the app. A
 * build without one links the release's. Subscribes to the app's version. */
function SaveApworld() {
  const version = useUpdate((s) => s.current);

  const { copied, flash } = useCopied();

  const [bundled, setBundled] = useState(false);

  const saved = !!copied;
  const name = version ? `znx.apworld ${version}` : "znx.apworld";
  const get = async () => {
    if (!bundled) {
      const { current, nightly } = useUpdate.getState();
      void openUrl(apworldUrl(current, nightly));
      return;
    }
    const path = await pickSave({
      defaultPath: "znx.apworld",
      filters: [{ name: "Archipelago world", extensions: ["apworld"] }],
    });
    if (!path) return;
    try {
      await call(commands.saveApworld(path));
      useShell.setPath("play.play.apworldError", undefined);
      flash("apworld");
    } catch (e) {
      useShell.setPath("play.play.apworldError", message(e));
    }
  };

  useEffect(() => {
    commands
      .apworldBundled()
      .then(setBundled, (e: unknown) =>
        console.debug("Couldn't ask for the apworld", e),
      );
  }, []);

  return (
    <TipButton
      label={saved ? "Saved" : "Save apworld"}
      tip={
        bundled
          ? `Save ${name}, built with this app, for Archipelago`
          : `Open ${name} on its release page`
      }
      variant="secondary"
      size="sm"
      onClick={() => void get()}
    >
      {saved ? <Check /> : <Download />}
      {saved ? "Saved" : "Save apworld"}
    </TipButton>
  );
}
