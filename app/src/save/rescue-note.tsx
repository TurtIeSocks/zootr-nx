import { TriangleAlert } from "lucide-react";
import type { SaveRescue } from "@/bindings";
import { issueUrl, openIssue } from "@/checks/report";
import { Callout } from "@/components/callout";
import { linkClass } from "@/components/styles";

/** A save's black screen rescues: where Link last got stuck, and a link
 * that opens a filled-in issue about it. */
export function RescueNote({ rescue }: { rescue: SaveRescue }) {
  const { count, stuck, age, exit, issue } = rescue;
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
      Black screen rescues: {count}. Last stuck at {stuck} as {age}
      {exit ? `, through ${exit}` : ""}.
    </Callout>
  );
}
