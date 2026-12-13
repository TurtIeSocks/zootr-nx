import { Plus } from "lucide-react";
import { useCallback, useMemo, useState } from "react";
import type { RunKind } from "@/bindings";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { linkClass } from "@/components/styles";
import { Label } from "@/components/ui/label";
import { type RunDraft, useTargetNames } from "@/features/runs/run-draft";
import { NameField, NoteField, TargetField } from "@/features/runs/run-fields";
import { seedReady, useSeedRead } from "@/features/runs/seed-read";
import { draftSource } from "@/features/runs/source-counts";
import { SourcePicker, type Start } from "@/features/runs/source-picker";
import { RequestProvider } from "@/lib/request-provider";
import { cn } from "@/lib/utils";
import { useConfig, useDevTools } from "@/stores/config";
import { loadDraft } from "@/stores/draft";
import { generateRun } from "@/stores/run-play";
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
 * its target, makes it, and opens its Play page. From a share string or a
 * seed number it also builds that seed. */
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
  const rows = useRuns((s) => s.rows);
  const devTools = useDevTools();
  // Kept between renders: the picker prices every run it is given, and a new
  // list on each keystroke in Name would have it do that again.
  const shown = useMemo(() => listed(rows, devTools), [rows, devTools]);
  const [draft, setDraft] = useState<RunDraft>({
    target: names[0] ?? "",
    name: nextName(rows),
    note: "",
  });
  const [describing, setDescribing] = useState(false);
  const [start, setStart] = useState<Start>(() => ({
    kind: from && rows.some((r) => r.run.id === from) ? "run" : "defaults",
    favorite: useConfig.getState().config.favorites[0]?.name ?? "",
    run: from ?? shown[0]?.run.id ?? "",
    share: "",
    file: "",
  }));
  const change = (patch: Partial<RunDraft>) =>
    setDraft((d) => ({ ...d, ...patch }));
  const pick = useCallback(
    (patch: Partial<Start>) => setStart((s) => ({ ...s, ...patch })),
    [],
  );
  const slot = start.kind === "slot";
  const shared = start.kind === "share";
  const seed = useSeedRead(start.share);
  const file = start.file.trim();
  const kind: RunKind = slot ? { type: "ap", file } : { type: "standard" };
  return (
    <RequestForm
      submit="Create playthrough"
      disabled={
        !draft.target || (slot && !file) || (shared && !seedReady(seed))
      }
      onSubmit={async () => {
        const made = await createRun(
          draft.target,
          draft.name.trim(),
          draft.note.trim(),
          kind,
        );
        const scope = { Run: made.id };
        if (start.kind === "favorite") {
          const { favorites } = useConfig.getState().config;
          const f = favorites.find((f) => f.name === start.favorite);
          if (f) await takeDraft(scope, f);
        } else if (start.kind === "run") {
          const d = await loadDraft(start.run);
          await takeDraft(scope, draftSource(d));
        }
        onMade();
        go({ tab: "Play", run: made.id });
        if (shared) await generateRun(made.id, start.share.trim());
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
        <SourcePicker value={start} onChange={pick} seed={seed} />
      </div>
      <TargetField draft={draft} onChange={change} label="Plays on" />
    </RequestForm>
  );
}
