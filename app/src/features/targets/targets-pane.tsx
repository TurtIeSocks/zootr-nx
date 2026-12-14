import { FolderInput, Plus } from "lucide-react";
import { useEffect } from "react";
import { Callout } from "@/components/callout";
import { PageHeader } from "@/components/page-header";
import { Button } from "@/components/ui/button";
import { UnsavedBar } from "@/components/unsaved-bar";
import { ImportTargetDialog } from "@/features/targets/import-target-dialog";
import { TargetCard } from "@/features/targets/target-card";
import {
  addCard,
  importCard,
  leaveTargets,
  resetCards,
  saveCards,
  useCardKeys,
  useInvalid,
  useSaveNotes,
  useTargetsEdited,
} from "@/features/targets/targets-cards";
import { VariablesCard } from "@/features/targets/variables-card";
import { useBusy, useRequestError, useRun } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";

/** The apps that run the game, edited together and saved at once. The
 * edits live in the cards' store: saved targets that change start the
 * cards again, and a reload of the same ones keeps them. The save notes
 * and why Save refused go when the page does. */
export function TargetsPane() {
  useEffect(() => leaveTargets, []);

  return (
    <RequestProvider inline>
      <TargetsForm />
    </RequestProvider>
  );
}

/** The cards, one each, with Add and Import in the header. Copying a
 * target and saving them all share the request, one at a time. It knows
 * only which cards there are: each draws its own fields. */
function TargetsForm() {
  const keys = useCardKeys();

  return (
    <>
      <PageHeader
        title="Targets"
        help="target"
        description="Where you play: what Play opens, and the folder the game loads mods from. Install writes the seed to every target."
        actions={
          <>
            <Button variant="secondary" onClick={addCard}>
              <Plus /> Add a Target
            </Button>
            <ImportTargetDialog onImport={importCard} />
          </>
        }
      />
      <SaveNotes />
      {keys.map((key) => (
        <TargetCard key={key} cardKey={key} />
      ))}
      <VariablesCard />
      <TargetsBar />
    </>
  );
}

/** What the last save changed on its own. */
function SaveNotes() {
  const notes = useSaveNotes();

  return notes.map((note) => (
    <Callout key={note} tone="info" icon={FolderInput}>
      {note}
    </Callout>
  ));
}

/** A bar with Save floating at the foot while the cards differ from the
 * saved targets. */
function TargetsBar() {
  const edited = useTargetsEdited();
  const invalid = useInvalid();
  const busy = useBusy();
  const error = useRequestError();
  const run = useRun();

  if (!edited) return null;

  return (
    <UnsavedBar
      message="Unsaved changes to targets"
      error={invalid || error}
      busy={busy}
      saveLabel="Save Targets"
      onDiscard={resetCards}
      onSave={() => saveCards(run)}
    />
  );
}
