import { useState } from "react";
import { Card } from "@/components/card";
import { namesAVariable } from "@/features/targets/targets-cards";
import { shown, VARIABLES, worksIn } from "@/features/targets/targets-draft";
import { useDevTools } from "@/stores/config";

/** Every variable a field can name, at the foot of the page: open while
 * a target names one. */
export function VariablesCard() {
  // Read once, so typing a variable doesn't spring it open.
  const [initial] = useState(namesAVariable);

  return (
    <Card>
      <details open={initial} className="px-4 py-3 text-[13px]">
        <summary className="cursor-pointer font-semibold text-[15px] text-ink">
          Variables
        </summary>
        <table className="mt-3 w-full text-left">
          <thead className="text-ink-faint text-xs">
            <tr>
              <th className="pb-1.5 font-medium">Variable</th>
              <th className="pb-1.5 font-medium">Works in</th>
              <th className="pb-1.5 font-medium">Becomes</th>
            </tr>
          </thead>
          <VariableRows />
        </table>
        <p className="mt-3 text-ink-muted">
          A ~ at the start of a path becomes your home folder, so a target
          shared from another computer works on yours.
        </p>
      </details>
    </Card>
  );
}

/** A row for each variable, those for the dev tools only while they're on.
 * It subscribes to that. */
function VariableRows() {
  const devTools = useDevTools();

  return (
    <tbody>
      {shown(VARIABLES, devTools).map((v) => (
        <tr key={v.name} className="border-line border-t align-top">
          <td className="type-mono py-1.5 pr-4">{v.name}</td>
          <td className="py-1.5 pr-4 text-ink-muted">{worksIn(v, devTools)}</td>
          <td className="py-1.5 text-ink-muted">{v.becomes}</td>
        </tr>
      ))}
    </tbody>
  );
}
