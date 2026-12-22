import { Check, Copy, X } from "lucide-react";
import { GhostButton } from "@/components/buttons/ghost";
import { Button } from "@/components/ui/button";
import { climb, type Distance, metres } from "@/lib/measure";
import { useCopied } from "@/lib/use-copied";
import { asLine, clear, useDistance, useMeasure } from "@/stores/measure";

/** Each distance's name, and how it reads. */
const PARTS: { part: keyof Distance; label: string }[] = [
  { part: "flat", label: "Flat" },
  { part: "rise", label: "Up or down" },
  { part: "straight", label: "Straight" },
];

/** How far the measurement goes, live while it runs, and what to do with
 * it. */
export function Readings() {
  const none = useMeasure((s) => s.now === null);

  if (none) return null;

  return (
    <>
      <dl className="grid grid-cols-3 gap-2">
        {PARTS.map(({ part, label }) => (
          <div key={part}>
            <dt className="text-ink-faint text-xs">{label}</dt>
            <Reading part={part} />
          </div>
        ))}
      </dl>
      <div className="flex gap-2">
        <CopyButton />
        <GhostButton onClick={clear}>
          <X />
          Clear
        </GhostButton>
      </div>
    </>
  );
}

/** One of the three distances, or that it isn't known: Link is on another
 * map, or the game is gone. */
function Reading({ part }: { part: keyof Distance }) {
  const d = useDistance();

  return (
    <dd className="font-semibold text-[15px] tabular-nums">
      {!d ? "Unknown" : part === "rise" ? climb(d.rise) : metres(d[part])}
    </dd>
  );
}

/** Copies the measurement as one line, for a note. Off while there's no
 * distance to copy. */
function CopyButton() {
  const known = useDistance() !== null;

  const { copied, copy } = useCopied();

  return (
    <Button
      variant="secondary"
      size="sm"
      disabled={!known}
      onClick={() => {
        const text = asLine();
        if (text) void copy("line", text);
      }}
    >
      {copied ? <Check /> : <Copy />}
      {copied ? "Copied" : "Copy"}
    </Button>
  );
}
