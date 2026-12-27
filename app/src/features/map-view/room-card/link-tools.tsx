import { Trash2 } from "lucide-react";
import { commands, type LinkLine } from "@/bindings";
import { Checkbox } from "@/components/ui/checkbox";
import { OptionSelect } from "@/components/ui/option-select";
import { atOf, VIAS } from "@/features/map-view/room-card/links";
import { useWrite } from "@/features/map-view/room-card/use-write";
import { WriteButton } from "@/features/map-view/room-card/write-button";
import { call } from "@/lib/api";

/** Props for {@link LinkTools}. */
interface LinkToolsProps {
  link: LinkLine;
  both: boolean;
  /** The link in words, for the controls' labels. */
  what: string;
}

/** A link's way, its switch, both ways, both ages where its ends are of
 * both, and its delete (C1's actions). */
export function LinkTools({ link, both, what }: LinkToolsProps) {
  const write = useWrite();

  const at = atOf(link);

  return (
    <div className="mt-1 flex items-center gap-2 text-[11px]">
      <OptionSelect
        options={VIAS}
        value={link.via}
        onValueChange={(via) =>
          write(() => call(commands.devChangeLink(at, { via }, "paired")))
        }
        aria-label={`Way of the ${what}`}
        className="h-6 min-w-0 max-w-24 flex-1 text-[11px]"
      />
      <Tick
        name="On"
        what={what}
        checked={!link.off}
        save={(on) => call(commands.devChangeLink(at, { off: !on }, "paired"))}
      />
      <Tick
        name="Both ways"
        what={what}
        checked={both}
        save={(on) => call(commands.devSetBoth(at, on))}
      />
      {link.both_ages !== null && (
        <Tick
          name="Both ages"
          what={what}
          checked={link.both_ages}
          save={(on) => call(commands.devSetAges(at, on))}
        />
      )}
      <WriteButton
        icon
        className="ml-auto"
        aria-label={`Delete the ${what}`}
        write={() => call(commands.devDeleteLink(at))}
      >
        <Trash2 />
      </WriteButton>
    </div>
  );
}

/** Props for {@link Tick}. */
interface TickProps {
  name: string;
  /** The link in words. */
  what: string;
  checked: boolean;
  save: (on: boolean) => Promise<unknown>;
}

/** One of the link's boxes, saved as it's ticked. */
function Tick({ name, what, checked, save }: TickProps) {
  const write = useWrite();

  return (
    // biome-ignore lint/a11y/noLabelWithoutControl: the checkbox inside is its control
    <label className="flex items-center gap-1 whitespace-nowrap">
      <Checkbox
        checked={checked}
        aria-label={`${name}: the ${what}`}
        onCheckedChange={(on) => write(() => save(on === true))}
      />
      {name}
    </label>
  );
}
