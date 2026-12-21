import { open } from "@tauri-apps/plugin-dialog";
import { FileAudio, X } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { Button } from "@/components/ui/button";
import { useRequestState } from "@/lib/request";
import { useScope } from "@/lib/scope";
import { saveDraft, useDraft } from "@/stores/draft";

/** The N64 ROM whose instruments play the packs' N64 sequences, and its
 * pick and clear buttons. */
export function N64Rom() {
  return (
    <div className="flex flex-wrap items-center gap-3">
      <div className="flex min-w-40 flex-1 flex-col">
        <span className="font-medium text-sm">N64 ROM</span>
        <RomPath />
      </div>
      <PickRom />
      <ClearRom />
    </div>
  );
}

/** Where the ROM is, or what one is for. */
function RomPath() {
  const rom = useDraft((s) => s.config.n64_rom);

  return (
    <span className="break-all text-ink-muted text-xs">
      {rom ??
        "Your N64 Ocarina of Time ROM (.z64), whose instruments play the packs' N64 sequences."}
    </span>
  );
}

/** Picks the ROM. */
function PickRom() {
  const rom = useDraft((s) => s.config.n64_rom);
  const scope = useScope();
  const save = useRequestState();

  const pick = () =>
    save.run(async () => {
      const path = await open({
        filters: [{ name: "N64 ROM", extensions: ["z64", "n64", "v64"] }],
      });
      if (path) await saveDraft({ n64_rom: path }, scope);
    });

  return (
    <Button variant="secondary" disabled={save.busy} onClick={pick}>
      <FileAudio /> {rom ? "Change" : "Choose ROM"}
    </Button>
  );
}

/** Clears the ROM, while there is one. */
function ClearRom() {
  const rom = useDraft((s) => s.config.n64_rom);
  const scope = useScope();
  const save = useRequestState();

  if (!rom) return null;

  return (
    <TipButton
      label="Clear the N64 ROM"
      tip="Leave the packs' N64 sequences out"
      size="icon"
      variant="ghost"
      disabled={save.busy}
      onClick={() => save.run(() => saveDraft({ n64_rom: null }, scope))}
    >
      <X />
    </TipButton>
  );
}
