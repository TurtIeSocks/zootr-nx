import { History } from "lucide-react";
import { DevCard } from "@/routes/dev/shared/cards";
import { load } from "@/routes/dev/values-tab/use-value";
import { useUi } from "@/stores/ui";

/** The names set lately, with the value set, each loaded with a click. */
export function RecentValues() {
  const recent = useUi((s) => s.dev.recent.values);

  if (recent.length === 0) return null;

  return (
    <DevCard title="Recent" icon={History}>
      <ul aria-label="Recent values" className="-mx-3 -mb-1">
        {recent.map((r) => (
          <li key={r.name}>
            <button
              type="button"
              onClick={() => load(r.name)}
              className="flex w-full cursor-pointer items-center gap-2 px-3 py-1 text-left text-[13px] hover:bg-surface-hover"
            >
              <span className="type-mono truncate">{r.name}</span>
              <span className="type-mono ml-auto shrink-0 text-ink-faint">
                {r.value}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </DevCard>
  );
}
