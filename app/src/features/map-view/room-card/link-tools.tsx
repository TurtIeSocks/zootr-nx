import { RotateCcw, Trash2 } from "lucide-react";
import { commands, type LinkLine } from "@/bindings";
import { Tip } from "@/components/tip";
import { Checkbox } from "@/components/ui/checkbox";
import { atOf } from "@/features/map-view/links";
import { useWrite } from "@/features/map-view/room-card/use-write";
import { WriteButton } from "@/features/map-view/room-card/write-button";
import { call } from "@/lib/api";
import { cn } from "@/lib/utils";

/** Props for {@link LinkTools}. */
interface LinkToolsProps {
  link: LinkLine;
  both: boolean;
  /** The link in words, for the controls' labels. */
  what: string;
}

/** A link's switch, both ways, both ages where its ends are of both, its
 * arrow's reset once that's placed, and its delete (C1's actions). */
export function LinkTools({ link, both, what }: LinkToolsProps) {
  const at = atOf(link);

  return (
    <div className="mt-1 flex items-center gap-2 text-[11px]">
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
      {link.ends && (
        <Tip tip="Put its arrow back where the map draws it">
          <WriteButton
            icon
            className="ml-auto"
            aria-label={`Reset the arrow of the ${what}`}
            write={() => call(commands.devPlaceLink(at, null))}
          >
            <RotateCcw />
          </WriteButton>
        </Tip>
      )}
      <WriteButton
        icon
        className={cn(!link.ends && "ml-auto")}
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
