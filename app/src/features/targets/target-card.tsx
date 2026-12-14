import { save as pickFile } from "@tauri-apps/plugin-dialog";
import {
  Check,
  ClipboardCopy,
  Download,
  ListChecks,
  Trash2,
} from "lucide-react";
import { useState } from "react";
import { commands } from "@/bindings";
import { Card } from "@/components/card";
import { TipButton } from "@/components/tip-button";
import { BuildNote } from "@/features/targets/build-note";
import { TargetField } from "@/features/targets/target-field";
import { TargetFindings } from "@/features/targets/target-findings";
import {
  cardFills,
  cardTarget,
  changeCard,
  checkCard,
  removeCard,
  useCardField,
  useCardFindings,
  useCardSaved,
} from "@/features/targets/targets-cards";
import {
  ADVANCED_FIELDS,
  type DraftField,
  FIELDS,
  shown,
} from "@/features/targets/targets-draft";
import { call } from "@/lib/api";
import { useRequest } from "@/lib/request";
import { useCopied } from "@/lib/use-copied";
import { useDevTools } from "@/stores/config";
import { useSeeds } from "@/stores/seeds";

/** Why a target that isn't saved can't be shared yet. */
const UNSAVED = "Save this target to share it";

/** Props for {@link TargetCard}. */
interface TargetCardProps {
  /** The card's key in the store, unique on the page, for the field ids. */
  cardKey: string;
}

/** One target's title and buttons, with Check, Remove, and Copy and
 * Download once it's saved, over its fields. It reads only what it
 * draws itself and each field its own value, so a keystroke in another
 * card or field doesn't draw it. */
export function TargetCard({ cardKey }: TargetCardProps) {
  const typed = useCardField(cardKey, "name");
  const release = useCardField(cardKey, "release");
  const findings = useCardFindings(cardKey);
  const saved = useCardSaved(cardKey);
  const devTools = useDevTools();

  const advanced = shown(ADVANCED_FIELDS, devTools);

  const { run } = useRequest();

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
          <CopyButton cardKey={cardKey} />
          <TipButton
            label={`Download ${title}`}
            tip={saved ? "Save this target to a file to share" : UNSAVED}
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

/** A card's Copy: puts the saved target on the clipboard to share, and says
 * "Copied" for a moment. It subscribes to the card's name and whether it's
 * saved. */
function CopyButton({ cardKey }: TargetCardProps) {
  const typed = useCardField(cardKey, "name");
  const saved = useCardSaved(cardKey);
  const { run } = useRequest();
  const { copied, flash } = useCopied();

  const name = typed.trim();
  const copy = () =>
    run(async () => {
      await navigator.clipboard.writeText(
        await call(commands.exportTarget(name)),
      );
      flash("target");
    });

  return (
    <TipButton
      label={`Copy ${typed || "New Target"}`}
      tip={!saved ? UNSAVED : copied ? "Copied" : "Copy this target to share"}
      variant="ghost"
      disabled={!saved}
      onClick={copy}
    >
      {copied ? <Check /> : <ClipboardCopy />}
    </TipButton>
  );
}
