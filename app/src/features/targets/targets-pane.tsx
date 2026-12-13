import { save as pickFile } from "@tauri-apps/plugin-dialog";
import {
  Check,
  ClipboardCopy,
  Download,
  FolderInput,
  ListChecks,
  Plus,
  Trash2,
} from "lucide-react";
import { useEffect, useState } from "react";
import { commands } from "@/bindings";
import { Callout } from "@/components/callout";
import { Card } from "@/components/card";
import { Field } from "@/components/field";
import { NativeSelect } from "@/components/native-select";
import { PageHeader } from "@/components/page-header";
import { PathInput } from "@/components/path-input";
import { TipButton } from "@/components/tip-button";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { UnsavedBar } from "@/components/unsaved-bar";
import { BuildNote } from "@/features/targets/build-note";
import { ImportTargetDialog } from "@/features/targets/import-target-dialog";
import { TargetFindings } from "@/features/targets/target-findings";
import {
  addCard,
  cardFills,
  cardTarget,
  changeCard,
  checkCard,
  importCard,
  leaveTargets,
  namesAVariable,
  removeCard,
  resetCards,
  saveCards,
  useCardField,
  useCardFindings,
  useCardKeys,
  useCardSaved,
  useInvalid,
  useSaveNotes,
  useTargetsEdited,
} from "@/features/targets/targets-cards";
import {
  ADVANCED_FIELDS,
  type DraftField,
  FIELDS,
  shown,
  VARIABLES,
  worksIn,
} from "@/features/targets/targets-draft";
import { call } from "@/lib/api";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { useCopied } from "@/lib/use-copied";
import { useDevTools } from "@/stores/config";
import { useSeeds } from "@/stores/seeds";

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
  const { busy, error, run } = useRequest();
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

/** Every variable a field can name, at the foot of the page: open while
 * a target names one. */
function VariablesCard() {
  const devTools = useDevTools();
  // Read once, so typing a variable doesn't spring it open.
  const [initial] = useState(namesAVariable);
  return (
    <Card>
      <details open={initial} className="px-4 py-3 text-[13px]">
        <summary className="cursor-pointer font-semibold text-[15px] text-ink">
          Variables
        </summary>
        <table className="mt-3 w-full text-left">
          <thead className="text-ink-faint text-xs">
            <tr>
              <th className="pb-1.5 font-medium">Variable</th>
              <th className="pb-1.5 font-medium">Works in</th>
              <th className="pb-1.5 font-medium">Becomes</th>
            </tr>
          </thead>
          <tbody>
            {shown(VARIABLES, devTools).map((v) => (
              <tr key={v.name} className="border-line border-t align-top">
                <td className="type-mono py-1.5 pr-4">{v.name}</td>
                <td className="py-1.5 pr-4 text-ink-muted">
                  {worksIn(v, devTools)}
                </td>
                <td className="py-1.5 text-ink-muted">{v.becomes}</td>
              </tr>
            ))}
          </tbody>
        </table>
        <p className="mt-3 text-ink-muted">
          A ~ at the start of a path becomes your home folder, so a target
          shared from another computer works on yours.
        </p>
      </details>
    </Card>
  );
}

/** Props for {@link TargetCard}. */
interface TargetCardProps {
  /** The card's key in the store, unique on the page, for the field ids. */
  cardKey: string;
}

/** One target's title and buttons, with Check, Remove, and Copy and
 * Download once it's saved, over its fields. It reads only what it
 * draws itself and each field its own value, so a keystroke in another
 * card or field doesn't draw it. */
function TargetCard({ cardKey }: TargetCardProps) {
  const typed = useCardField(cardKey, "name");
  const release = useCardField(cardKey, "release");
  const findings = useCardFindings(cardKey);
  const saved = useCardSaved(cardKey);
  const devTools = useDevTools();
  const advanced = shown(ADVANCED_FIELDS, devTools);
  const { run } = useRequest();
  const { copied, flash } = useCopied();
  const name = typed.trim();
  const title = typed || "New Target";
  const appGone = useSeeds(
    (s) => s.status.targets.find((t) => t.name === name)?.app === false,
  );
  const dirGone = useSeeds(
    (s) => s.status.targets.find((t) => t.name === name)?.mod_dir === false,
  );
  // Read once, so clearing the fields doesn't close the section on them.
  const [advancedOpen] = useState(() => cardFills(cardKey, advanced));
  const copy = () =>
    run(async () => {
      await navigator.clipboard.writeText(
        await call(commands.exportTarget(name)),
      );
      flash("target");
    });
  const check = () =>
    run(async () =>
      checkCard(cardKey, await call(commands.checkTarget(cardTarget(cardKey)))),
    );
  const download = () =>
    run(async () => {
      const file = await pickFile({
        defaultPath: `${name}.json`,
        filters: [{ name: "Target", extensions: ["json"] }],
      });
      if (file) await call(commands.saveTarget(name, file));
    });
  const unsaved = "Save this target to share it";
  const fieldRow = (field: DraftField, warn?: string) => (
    <CardField key={field.key} cardKey={cardKey} field={field} warn={warn} />
  );

  return (
    <Card
      title={release ? `${title} (${release})` : title}
      action={
        <>
          <TipButton
            label={`Check ${title}`}
            tip="Test this target's app and folders"
            variant="ghost"
            onClick={check}
          >
            <ListChecks />
          </TipButton>
          <TipButton
            label={`Copy ${title}`}
            tip={
              !saved ? unsaved : copied ? "Copied" : "Copy this target to share"
            }
            variant="ghost"
            disabled={!saved}
            onClick={copy}
          >
            {copied ? <Check /> : <ClipboardCopy />}
          </TipButton>
          <TipButton
            label={`Download ${title}`}
            tip={saved ? "Save this target to a file to share" : unsaved}
            variant="ghost"
            disabled={!saved}
            onClick={download}
          >
            <Download />
          </TipButton>
          <TipButton
            label={`Remove ${title}`}
            tip="Remove this target"
            variant="ghost"
            onClick={() => removeCard(cardKey)}
          >
            <Trash2 />
          </TipButton>
        </>
      }
    >
      <div className="grid gap-4 px-4 pt-2 pb-4">
        <BuildNote name={name} />
        {findings && <TargetFindings findings={findings} />}
        {FIELDS.map((field) =>
          fieldRow(
            field,
            saved ? missing(field.key, appGone, dirGone) : undefined,
          ),
        )}
        <details className="text-[13px]" open={advancedOpen}>
          <summary className="cursor-pointer text-ink-muted">Advanced</summary>
          <div className="grid gap-4 pt-3">
            {advanced.map((field) => fieldRow(field))}
          </div>
        </details>
      </div>
    </Card>
  );
}

/** What a saved target's `key` field names that status didn't find, if
 * anything. */
function missing(key: string, appGone: boolean, dirGone: boolean) {
  if (key === "app" && appGone) return "App not found";
  if (key === "mod_dir" && dirGone) return "Mod folder not found";
  return undefined;
}

/** Props for {@link CardField}. */
interface CardFieldProps {
  cardKey: string;
  field: DraftField;
  /** Replaces the hint while set. */
  warn?: string;
}

/** A card's field, bound to its value in the store: the generic
 * {@link TargetField} drawn by what it holds alone, so a keystroke draws
 * this field and no other. */
function CardField({ cardKey, field, warn }: CardFieldProps) {
  const value = useCardField(cardKey, field.key);
  return (
    <TargetField
      id={`${cardKey}-${field.key}`}
      field={field}
      value={value}
      warn={warn}
      onChange={(next) => changeCard(cardKey, { [field.key]: next })}
    />
  );
}

/** Props for {@link TargetField}. */
interface TargetFieldProps {
  id: string;
  field: DraftField;
  value: string;
  /** Replaces the hint while set. */
  warn?: string;
  onChange: (value: string) => void;
}

/** A labelled field: a choice, a path with Browse, the settings lines, or
 * a line of text. */
export function TargetField({
  id,
  field,
  value,
  warn,
  onChange,
}: TargetFieldProps) {
  const { key, label, help, hint, pick, multiline, choices } = field;
  return (
    <Field id={id} label={label} help={help} hint={hint} warn={warn}>
      {choices ? (
        <NativeSelect
          id={id}
          value={value}
          onChange={(e) => onChange(e.target.value)}
        >
          {choices.map((c) => (
            <option key={c.value} value={c.value}>
              {c.label}
            </option>
          ))}
        </NativeSelect>
      ) : pick ? (
        <PathInput id={id} pick={pick} value={value} onChange={onChange} />
      ) : multiline ? (
        <Textarea
          id={id}
          className="type-mono"
          value={value}
          onChange={(e) => onChange(e.target.value)}
        />
      ) : (
        <Input
          id={id}
          className={key === "name" ? "" : "type-mono"}
          value={value}
          onChange={(e) => onChange(e.target.value)}
        />
      )}
    </Field>
  );
}
