import { Plus } from "lucide-react";
import { useState } from "react";
import type { RunKind } from "@/bindings";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { linkClass } from "@/components/styles";
import { Label } from "@/components/ui/label";
import { RequestProvider } from "@/lib/request-provider";
import { cn } from "@/lib/utils";
import { type RunDraft, useTargetNames } from "@/playthroughs/run-draft";
import { NameField, NoteField, TargetField } from "@/playthroughs/run-fields";
import { draftSource } from "@/playthroughs/source-counts";
import { SourcePicker, type Start } from "@/playthroughs/source-picker";
import { useConfig, useDevTools } from "@/stores/config";
import { loadDraft } from "@/stores/draft";
import { createRun, listed, nextName, useRuns } from "@/stores/runs";
import { takeDraft } from "@/stores/seeds";
import { go } from "@/stores/shell";

/** Props for {@link NewRunDialog}. */
interface NewRunDialogProps {
  open: boolean;
  onClose: () => void;
  /** A playthrough's id: opens with Another playthrough picked and that
   * one selected, which is how "New playthrough with these" asks. */
  from?: string;
}

/** Asks for a new playthrough's name, where its settings start from and
 * its target, makes it, and opens its Play page. */
export function NewRunDialog({ open, onClose, from }: NewRunDialogProps) {
  return (
    <BasicDialog
      open={open}
      onClose={onClose}
      title="New playthrough"
      description="A seed with its own save."
    >
      <RequestProvider inline>
        <NewRunForm onMade={onClose} from={from} />
      </RequestProvider>
    </BasicDialog>
  );
}

/** The dialog's form. Copying a playthrough and an Archipelago slot are
 * offered only once there is a run to compare with: the first is
 * Standard. */
function NewRunForm({ onMade, from }: { onMade: () => void; from?: string }) {
  const names = useTargetNames();
  const [rows] = useRuns.usePath("rows");
  const [favorites] = useConfig.usePath("config.favorites");
  const devTools = useDevTools();
  const shown = listed(rows, devTools);
  const [draft, setDraft] = useState<RunDraft>({
    target: names[0] ?? "",
    name: nextName(rows),
    note: "",
  });
  const [describing, setDescribing] = useState(false);
  const [start, setStart] = useState<Start>(() => ({
    kind: from && rows.some((r) => r.run.id === from) ? "run" : "defaults",
    favorite: favorites[0]?.name ?? "",
    run: from ?? shown[0]?.run.id ?? "",
    file: "",
  }));
  const change = (patch: Partial<RunDraft>) =>
    setDraft((d) => ({ ...d, ...patch }));
  const slot = start.kind === "slot";
  const file = start.file.trim();
  const kind: RunKind = slot ? { type: "ap", file } : { type: "standard" };
  return (
    <RequestForm
      submit="Create playthrough"
      disabled={!draft.target || (slot && !file)}
      onSubmit={async () => {
        const made = await createRun(
          draft.target,
          draft.name.trim(),
          draft.note.trim(),
          kind,
        );
        const scope = { Run: made.id };
        if (start.kind === "favorite") {
          const f = favorites.find((f) => f.name === start.favorite);
          if (f) await takeDraft(scope, f);
        } else if (start.kind === "run") {
          const d = await loadDraft(start.run);
          await takeDraft(scope, draftSource(d));
        }
        onMade();
        go({ tab: "Play", run: made.id });
      }}
    >
      <div className="flex flex-col gap-1.5">
        <NameField draft={draft} onChange={change} />
        {describing ? (
          <NoteField draft={draft} onChange={change} />
        ) : (
          <button
            type="button"
            className={cn(
              linkClass,
              "inline-flex items-center gap-1.5 self-start text-[13px] text-ink-muted no-underline hover:text-ink",
            )}
            onClick={() => setDescribing(true)}
          >
            <Plus className="size-3.5" />
            Add a description
          </button>
        )}
      </div>
      <div className="flex flex-col gap-1.5">
        <Label>Settings start from</Label>
        <SourcePicker
          value={start}
          onChange={(patch) => setStart((s) => ({ ...s, ...patch }))}
          runs={shown}
          favorites={favorites}
        />
      </div>
      <TargetField draft={draft} onChange={change} label="Plays on" />
    </RequestForm>
  );
}
