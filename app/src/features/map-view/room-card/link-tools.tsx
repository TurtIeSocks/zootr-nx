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

/** A link's way, its switch, both ways, and its delete (C1's actions). */
export function LinkTools({ link, both, what }: LinkToolsProps) {
  const write = useWrite();

  const at = atOf(link);

  return (
    <div className="mt-1 flex items-center gap-2 text-[11px]">
      <OptionSelect
        options={VIAS}
        value={link.via}
        onValueChange={(via) =>
          write(() => call(commands.devChangeLink(at, null, null, via, null)))
        }
        aria-label={`Way of the ${what}`}
        className="h-6 w-24 text-[11px]"
      />
      {/* biome-ignore lint/a11y/noLabelWithoutControl: the checkbox inside is its control */}
      <label className="flex items-center gap-1">
        <Checkbox
          checked={!link.off}
          aria-label={`On: the ${what}`}
          onCheckedChange={(on) =>
            write(() =>
              call(commands.devChangeLink(at, null, null, null, on !== true)),
            )
          }
        />
        On
      </label>
      {/* biome-ignore lint/a11y/noLabelWithoutControl: the checkbox inside is its control */}
      <label className="flex items-center gap-1">
        <Checkbox
          checked={both}
          aria-label={`Both ways: the ${what}`}
          onCheckedChange={(on) =>
            write(() => call(commands.devSetBoth(at, on === true)))
          }
        />
        Both ways
      </label>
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
