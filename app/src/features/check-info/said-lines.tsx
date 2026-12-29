import type { HintRead } from "@/bindings";
import { saidText } from "@/lib/checks/hints";

/** Props for {@link SaidLines}. */
interface SaidLinesProps {
  says: HintRead[];
  className?: string;
}

/** What a read hint says, a line for each item it names. */
export function SaidLines({ says, className }: SaidLinesProps) {
  // Two trials' bars can name one medallion's place in the same words.
  const lines = [...new Set(says.map(saidText))];

  return lines.map((line) => (
    <p key={line} className={className}>
      {line}
    </p>
  ));
}
