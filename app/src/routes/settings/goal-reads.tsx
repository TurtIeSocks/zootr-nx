import { useEffect, useState } from "react";
import { commands, type GoalCheck } from "@/bindings";

/** Props for {@link GoalReads}. */
interface GoalReadsProps {
  /** The goal as typed so far. */
  text: string;
}

/** Shows the size once a goal makes more than this share of its most. */
const NEAR = 0.5;

/** What a goal reads as while it's typed, or why it can't be one, and its
 * size once it nears the most a goal may make. Nothing while it's blank. */
export function GoalReads({ text }: GoalReadsProps) {
  const [check, setCheck] = useState<GoalCheck>();

  useEffect(() => {
    let live = true;
    if (text.trim())
      void commands.goalCheck(text).then((c) => live && setCheck(c));
    else setCheck(undefined);
    return () => {
      live = false;
    };
  }, [text]);

  if (!check) return null;

  if (check.kind === "Refused")
    return <p className="text-danger-ink text-xs">{check.error}</p>;

  return (
    <p className="text-ink-muted text-xs">
      Reads as: {check.reads}
      {check.size > check.most * NEAR && (
        <span className="ml-1 tabular-nums">
          ({check.size} of {check.most} words)
        </span>
      )}
    </p>
  );
}
