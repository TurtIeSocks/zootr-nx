import { useChecks } from "@/stores/checks";

/** Props for {@link PickRing}. */
interface PickRingProps {
  /** The pick that opens the mark's card. */
  pick: string;
  r: number;
}

/** The ring round a mark whose card is open, and otherwise only where the
 * mark takes the pointer. */
export function PickRing({ pick, r }: PickRingProps) {
  const lit = useChecks((s) => s.picked === pick);

  return (
    <circle
      r={r * 1.35}
      fill="transparent"
      stroke={lit ? "var(--color-focus)" : "none"}
      strokeWidth={r * 0.25}
    />
  );
}
