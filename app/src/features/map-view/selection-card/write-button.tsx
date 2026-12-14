import { useSelectedChecks } from "@/features/map-view/selection-card/use-selected-checks";
import { SubmitButton } from "@/features/map-view/submit-button";

/** The Selection card's submit, naming how many checks it writes to: off
 * until the form asks for something, or with none to write to. */
export function WriteButton({ asks }: { asks: boolean }) {
  const checks = useSelectedChecks();

  return (
    <SubmitButton off={!asks || checks.length === 0} className="self-end">
      Write to {checks.length}
    </SubmitButton>
  );
}
