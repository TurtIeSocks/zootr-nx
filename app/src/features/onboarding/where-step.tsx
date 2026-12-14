import { open as pickFolder } from "@tauri-apps/plugin-dialog";
import { FileUp, FolderOpen, type LucideIcon, Pencil } from "lucide-react";
import { useEffect } from "react";
import { commands } from "@/bindings";
import { RequestError } from "@/components/request-error";
import { fill } from "@/features/onboarding/where";
import { WhereForm } from "@/features/onboarding/where-form";
import { BLANK, ImportDialog, toTarget } from "@/features/targets";
import { call } from "@/lib/api";
import { useRequest } from "@/lib/request";
import { useSetup } from "@/stores/setup";

/** What a folder that isn't recognized is told. */
const UNKNOWN = "Couldn't tell what this folder holds.";

/** The second step: three ways to add a target, then the target's form with
 * Check. Call it inside a request. Subscribes to whether a form shows. */
export function WhereStep() {
  const choosing = useSetup((s) => s.where.draft === null);

  return choosing ? <Choices /> : <WhereForm />;
}

/** Props for {@link Choice}. */
interface ChoiceProps {
  icon: LucideIcon;
  heading: string;
  text: string;
  onClick: () => void;
}

/** One way to add a target. */
function Choice({ icon: Icon, heading, text, onClick }: ChoiceProps) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="flex cursor-pointer flex-col items-start gap-1.5 rounded-lg border border-line bg-surface p-4 text-left shadow-xs transition-colors duration-(--duration-fast) ease-out hover:border-ink-muted"
    >
      <Icon aria-hidden className="size-5 text-primary-ink" />
      <span className="font-semibold text-[15px] text-ink">{heading}</span>
      <span className="text-[13px] text-ink-muted">{text}</span>
    </button>
  );
}

/** The three ways to add a target. */
function Choices() {
  const { run } = useRequest();

  const folder = () =>
    run(async () => {
      const path = await pickFolder({ directory: true });
      if (!path) return;
      const found = await call(commands.detectTarget(path));
      fill(found.target, found.shape === null ? UNKNOWN : "");
    });

  // The dialog closes when the choices go.
  useEffect(() => () => useSetup.setState({ importing: undefined }), []);

  return (
    <>
      <div className="grid gap-3 sm:grid-cols-3">
        <Choice
          icon={FolderOpen}
          heading="Choose Your Game Folder"
          text="Fills the target in from what the folder holds. For a game with a launcher, pick its version folder or your profile."
          onClick={folder}
        />
        <Choice
          icon={FileUp}
          heading="Open a Shared Target File"
          text="Paste a target someone shared, or open its file."
          onClick={() => useSetup.setState({ importing: true })}
        />
        <Choice
          icon={Pencil}
          heading="Fill It In Yourself"
          text="Type in the app and the folder the game loads mods from."
          onClick={() => fill(toTarget(BLANK))}
        />
      </div>
      <RequestError />
      <Importing />
    </>
  );
}

/** The dialog to paste a shared target in. Subscribes to whether it shows. */
function Importing() {
  const open = useSetup((s) => s.importing ?? false);

  return (
    <ImportDialog
      open={open}
      onClose={() => useSetup.setState({ importing: false })}
      onImport={fill}
    />
  );
}
