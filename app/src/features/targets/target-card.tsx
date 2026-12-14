import { save as pickFile } from "@tauri-apps/plugin-dialog";
import {
  Check,
  ClipboardCopy,
  Download,
  ListChecks,
  Trash2,
} from "lucide-react";
import { commands } from "@/bindings";
import { Card } from "@/components/card";
import { TipButton } from "@/components/tip-button";
import { AdvancedFields } from "@/features/targets/advanced-fields";
import { BuildNote } from "@/features/targets/build-note";
import { CardFindings } from "@/features/targets/card-findings";
import { CheckedField } from "@/features/targets/checked-field";
import {
  cardTarget,
  checkCard,
  removeCard,
  useCardField,
  useCardSaved,
} from "@/features/targets/targets-cards";
import { FIELDS } from "@/features/targets/targets-draft";
import { call } from "@/lib/api";
import { useRequest } from "@/lib/request";
import { useCopied } from "@/lib/use-copied";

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
  const { run } = useRequest();

  const name = typed.trim();

  const title = typed || "New Target";

  const check = () =>
    run(async () =>
      checkCard(cardKey, await call(commands.checkTarget(cardTarget(cardKey)))),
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
          <DownloadButton cardKey={cardKey} />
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
        <CardFindings cardKey={cardKey} />
        {FIELDS.map((field) => (
          <CheckedField key={field.key} cardKey={cardKey} field={field} />
        ))}
        <AdvancedFields cardKey={cardKey} />
      </div>
    </Card>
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

/** A card's Download: saves the saved target to a file to share. It
 * subscribes to the card's name and whether it's saved. */
function DownloadButton({ cardKey }: TargetCardProps) {
  const typed = useCardField(cardKey, "name");
  const saved = useCardSaved(cardKey);
  const { run } = useRequest();

  const name = typed.trim();
  const download = () =>
    run(async () => {
      const file = await pickFile({
        defaultPath: `${name}.json`,
        filters: [{ name: "Target", extensions: ["json"] }],
      });
      if (file) await call(commands.saveTarget(name, file));
    });

  return (
    <TipButton
      label={`Download ${typed || "New Target"}`}
      tip={saved ? "Save this target to a file to share" : UNSAVED}
      variant="ghost"
      disabled={!saved}
      onClick={download}
    >
      <Download />
    </TipButton>
  );
}
