import { commands, type LinkLine } from "@/bindings";
import { SaveField } from "@/features/map-view/room-card/save-field";
import { RuleLineView } from "@/features/map-view/rule-line-view";
import { call } from "@/lib/api";

/** A way into a part, with its need to change: saved in its entry of
 * yours, or a new one written over derive's. */
export function LinkEdit({ link }: { link: LinkLine }) {
  return (
    <RuleLineView line={link.line} disk>
      <SaveField
        value={link.line.needs}
        label={`Needs of the ${link.line.what}`}
        mono
        save={(needs) =>
          call(
            commands.devSetLink(
              link.leaf,
              link.from,
              link.to,
              link.to_part,
              link.via,
              needs,
            ),
          )
        }
      />
    </RuleLineView>
  );
}
