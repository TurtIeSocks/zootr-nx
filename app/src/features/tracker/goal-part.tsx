import type { Gate } from "@/bindings";
import { Tip } from "@/components/tip";
import { useItems } from "@/stores/items";

/** Props for {@link GoalPart}. */
interface GoalPartProps {
  gate: Gate;
  /** The part's place in the gate's line, or in its way. */
  part: number;
  /** The way it's a part of, when the goal is an `or`. */
  way?: number;
}

/** Whether a goal part's label is an `N of`, which counts as pips. */
const N_OF = /^\d+ of\b/;
/** A whole number, as a count's `want` is. */
const COUNT = /^\d+$/;

/** One part of a goal: ✓ or ○, its words, and how far as `have/N`, an
 * `N of` with pips before it. A part that couldn't be read says why on
 * hover. */
export function GoalPart({ gate, part, way }: GoalPartProps) {
  const mark = useItems((s) =>
    way === undefined
      ? s.goals[gate]?.progress.parts[part]
      : s.goals[gate]?.progress.ways[way]?.parts[part],
  );

  if (!mark) return null;

  const { now, want, met, error } = mark;
  const counted = now !== null && want !== null && COUNT.test(want);

  return (
    <li
      className="flex items-center gap-1"
      aria-label={`${mark.reads}: ${met ? "done" : "not yet"}`}
    >
      {error ? (
        <Tip focusable tip={error}>
          <span className="w-3 text-center">?</span>
        </Tip>
      ) : (
        <span aria-hidden className="w-3 text-center">
          {met ? "✓" : "○"}
        </span>
      )}
      <span>{mark.reads}</span>
      {counted && N_OF.test(mark.label) && (
        <Pips have={Number(now)} want={Number(want)} />
      )}
      {counted && (
        <span className="tabular-nums opacity-75">
          {now}/{want}
        </span>
      )}
    </li>
  );
}

/** A pip that counts, and one still to come. */
const [FILLED, EMPTY] = [
  "size-1.5 rounded-full bg-current",
  "size-1.5 rounded-full border border-current opacity-50",
];

/** `want` pips, the first `have` filled. */
function Pips({ have, want }: { have: number; want: number }) {
  return (
    <span aria-hidden className="ml-0.5 inline-flex gap-0.5">
      {Array.from({ length: want }, (_, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: a pip is its place.
        <span key={i} className={i < have ? FILLED : EMPTY} />
      ))}
    </span>
  );
}
