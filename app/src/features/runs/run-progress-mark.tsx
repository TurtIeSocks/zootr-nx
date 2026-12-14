import type { ComponentProps } from "react";
import type { RunRow } from "@/bindings";
import { RunMark } from "@/components/run-mark";
import { useRunFound, useRunTotal } from "@/features/runs/progress";

/** Props for {@link RunProgressMark}. */
interface RunProgressMarkProps {
  row: RunRow;
  size?: ComponentProps<typeof RunMark>["size"];
}

/** A playthrough's mark with its checks found, once its save says. Subscribes
 * to how many are found and in all. */
export function RunProgressMark({ row, size }: RunProgressMarkProps) {
  const found = useRunFound(row);
  const total = useRunTotal(row);

  return (
    <RunMark
      state={row.state}
      progress={
        found === undefined || total === undefined
          ? undefined
          : { found, total }
      }
      size={size}
    />
  );
}
