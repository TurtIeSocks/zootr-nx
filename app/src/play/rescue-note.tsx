import { TriangleAlert } from "lucide-react";
import type { RescueNote as Note } from "@/bindings";
import { issueUrl, openIssue } from "@/checks/report";
import { Callout } from "@/components/callout";
import { linkClass } from "@/components/styles";

/** A black screen rescue the app saw on the seed: where Link got stuck,
 * and a link that opens a filled-in issue about it. */
export function RescueNote({ rescue }: { rescue: Note }) {
  const { says, issue } = rescue;
  const report = () =>
    openIssue((v) => issueUrl(issue.title, issue.body.split("\n"), v));
  return (
    <Callout
      tone="gold"
      icon={TriangleAlert}
      action={
        <button
          type="button"
          className={linkClass}
          onClick={() => void report()}
        >
          Report on GitHub
        </button>
      }
    >
      Black screen rescue. {says}
    </Callout>
  );
}
