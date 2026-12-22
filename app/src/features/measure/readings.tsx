import { Check, Copy, X } from "lucide-react";
import { GhostButton } from "@/components/buttons/ghost";
import { Button } from "@/components/ui/button";
import { climb, type Distance, metres } from "@/lib/measure";
import { useCopied } from "@/lib/use-copied";
import {
  asLine,
  clear,
  shown,
  useDistance,
  useMeasure,
} from "@/stores/measure";

/** Each distance's name, and how it reads. */
const PARTS: { part: keyof Distance; label: string }[] = [
  { part: "flat", label: "Flat" },
  { part: "rise", label: "Up or down" },
  { part: "straight", label: "Straight" },
];

/** How far the measurement goes, live while it runs, and what to do with
 * it. */
export function Readings() {
  const none = useMeasure((s) => shown(s) === null);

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

/** What one of the three distances says. It isn't known while Link is on
 * another map or the game is gone, and with no heights, straight there is
 * the flat distance at least. */
function said(part: keyof Distance, d: Distance | null) {
  if (!d) return "Unknown";
  if (part === "rise") return d.rise === null ? "Unknown" : climb(d.rise);
  const far = metres(d[part]);
  return part === "straight" && d.rise === null ? `At least ${far}` : far;
}

/** One of the three distances. */
function Reading({ part }: { part: keyof Distance }) {
  const d = useDistance();

  return (
    <dd className="font-semibold text-[15px] tabular-nums">{said(part, d)}</dd>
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
