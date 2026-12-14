import { Field } from "@/components/field";
import { Segmented } from "@/components/ui/segmented";
import { GameDump } from "@/features/targets";
import { useConfig } from "@/stores/config";
import { useNoDump } from "@/stores/seeds";

const ANSWERS = [
  { id: "yes", label: "Yes" },
  { id: "no", label: "No" },
] as const;

/** Props for {@link DumpFields}. */
interface DumpFieldsProps {
  /** Whether to draw the game's own icons from the dump. */
  icons: boolean;
  onIcons: (on: boolean) => void;
}

/** The game dump, and once it's ready, whether the app uses the game's own
 * icons from it. */
export function DumpFields({ icons, onIcons }: DumpFieldsProps) {
  return (
    <div className="grid gap-4 px-4 pt-2 pb-4">
      <KeyedDump />
      <IconsQuestion icons={icons} onIcons={onIcons} />
    </div>
  );
}

/** The dump's picker, drawn anew when the dump changes. Subscribes to the
 * dump. */
function KeyedDump() {
  const game = useConfig((s) => s.config.game);

  return <GameDump key={game} />;
}

/** Whether to use the game's own icons, asked once the dump is ready.
 * Subscribes to the dump and whether it's missing. */
function IconsQuestion({ icons, onIcons }: DumpFieldsProps) {
  const game = useConfig((s) => s.config.game);

  const noDump = useNoDump();

  if (game === null || noDump) return null;

  return (
    <Field
      label="Use the Game's Own Icons?"
      hint="zootr-nx doesn't include any of the game's art. These are read from your dump, on this computer."
    >
      <Segmented
        aria-label="Game icons"
        options={ANSWERS}
        value={icons ? "yes" : "no"}
        onValueChange={(a) => onIcons(a === "yes")}
      />
    </Field>
  );
}
