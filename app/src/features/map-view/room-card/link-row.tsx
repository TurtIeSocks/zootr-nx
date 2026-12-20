import { commands, type LinkLine } from "@/bindings";
import { LinkTools } from "@/features/map-view/room-card/link-tools";
import { atOf } from "@/features/map-view/room-card/links";
import { RuleForm } from "@/features/map-view/room-card/rule-form";
import { Unreviewed } from "@/features/map-view/room-card/unreviewed";
import { call } from "@/lib/api";
import { cn } from "@/lib/utils";

/** Props for {@link LinkRow}. */
interface LinkRowProps {
  link: LinkLine;
  place: string;
  /** The part it goes to, named. */
  to: string;
  /** Its link back makes a pair with it. */
  both: boolean;
  /** Opens the part it goes to. */
  onOpen: () => void;
}

/** A link out of a part in a moved place: its rule and note, its way,
 * whether it's on or goes both ways, and its delete. */
export function LinkRow({ link, place, to, both, onOpen }: LinkRowProps) {
  const at = atOf(link);
  const what = `link to ${to} by ${link.via}`;

  return (
    <li className={cn("mt-1.5", link.off && "opacity-60")}>
      <div className="flex flex-wrap items-center gap-x-1.5 text-xs">
        <button
          type="button"
          className="text-left hover:underline"
          onClick={onOpen}
        >
          to {to}
        </button>
        <span className="text-ink-faint">by {link.via}</span>
        {both && <span className="text-[11px] text-ink-faint">both ways</span>}
        {link.off && <span className="text-[11px] text-danger-ink">off</span>}
        {link.line.guess && <Unreviewed entry={{ kind: "link", at }} />}
      </div>
      <RuleForm
        key={`${link.line.needs}\n${link.line.why}`}
        place={place}
        needs={link.line.needs}
        why={link.line.why}
        label={`Needs of the ${what}`}
        save={(needs, why) =>
          call(commands.devChangeLink(at, needs, why, null, null))
        }
      />
      <LinkTools link={link} both={both} what={what} />
    </li>
  );
}
