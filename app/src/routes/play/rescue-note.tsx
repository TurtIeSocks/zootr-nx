import { TriangleAlert } from "lucide-react";
import type { RescueNote as Note } from "@/bindings";
import { Callout } from "@/components/callout";
import { linkClass } from "@/components/styles";
import { reportBug } from "@/stores/report";

/** A black screen rescue the app saw on the seed: where Link got stuck,
 * and a link that opens Report a bug with it. */
export function RescueNote({ rescue }: { rescue: Note }) {
  const { says, issue } = rescue;
  const report = () => reportBug(`${issue.title}\n${issue.body}`, "seed");

  return (
    <Callout
      tone="gold"
      icon={TriangleAlert}
      action={
        <button type="button" className={linkClass} onClick={report}>
          Report a bug
        </button>
      }
    >
      Black screen rescue. {says}
    </Callout>
  );
}
