import { RotateCcw } from "lucide-react";
import { useState } from "react";
import type { FlagRow as FlagRowData, Info } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { Tip } from "@/components/tip";
import { TipButton } from "@/components/tip-button";
import { ChangedDot } from "@/components/ui/badge";
import { StagedInput } from "@/features/items-editor";
import { useRequestState } from "@/lib/request";
import { stage } from "@/lib/save/tabs";
import { cn } from "@/lib/utils";
import { elementKind, isArray, kindWord } from "@/routes/save/flag-kinds";
import { useDevTools } from "@/stores/config";

/** A row's field, for one element. */
const infoOf = (row: FlagRowData): Info => ({
  kind: elementKind(row.kind),
  input: row.input,
  choices: row.choices,
  default: row.default,
});

/** Props for {@link FlagRow}. */
interface FlagRowProps {
  row: FlagRowData;
}

/** One value: its name and type, then its field, or one per element for
 * an array once opened. */
export function FlagRow({ row }: FlagRowProps) {
  const reset = useRequestState();

  // biome-ignore lint/plugin: the toggle in the row writes it and the elements under the row read it, siblings that meet here
  const [open, setOpenRow] = useState(false);

  const array = isArray(row.kind);

  const edit = (index: number) => (value: string) =>
    stage([{ hash: row.hash, index, value }]);
  const resettable =
    row.changed && row.default !== null && row.input !== "read" && !array;

  return (
    <div className="flex flex-col gap-1 py-1 pr-3 pl-9 text-[13px]">
      <div className="flex items-center gap-3">
        <Tip tip={row.name}>
          <span className="min-w-0 flex-1 truncate font-mono">
            {row.name}
            {row.label && (
              <span className="ml-2 font-sans text-ink-muted">{row.label}</span>
            )}
          </span>
        </Tip>
        {row.staged && (
          <>
            <ChangedDot className="size-2" />
            <span className="sr-only">Staged</span>
          </>
        )}
        <KindWord kind={row.kind} />
        <div className="w-56 shrink-0">
          {row.values.length === 0 ? (
            <span className="text-ink-muted text-xs">
              {row.size} bytes, read only
            </span>
          ) : array ? (
            <GhostButton onClick={() => setOpenRow(!open)}>
              {open ? "Hide" : "Show"} {row.values.length} elements
            </GhostButton>
          ) : (
            <StagedInput
              info={infoOf(row)}
              value={row.values[0] ?? ""}
              label={row.name}
              onCommit={edit(0)}
            />
          )}
        </div>
        <TipButton
          label={`Reset ${row.name}`}
          tip={`Back to ${row.default}`}
          variant="ghost"
          className={cn(!resettable && "invisible")}
          onClick={() => {
            const to = row.default;
            if (to !== null) reset.run(() => edit(0)(to));
          }}
        >
          <RotateCcw />
        </TipButton>
      </div>
      {array && open && (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] gap-2 pl-4">
          {row.values.map((v, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: an element is its position
            <div key={i} className="flex flex-col gap-0.5">
              <span className="text-ink-muted text-xs">[{i}]</span>
              <StagedInput
                info={infoOf(row)}
                value={v}
                label={`${row.name}[${i}]`}
                onCommit={edit(i)}
              />
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

/** Props for {@link KindWord}. */
interface KindWordProps {
  kind: string;
}

/** A value's type in words. Subscribes to dev tools, which name types
 * differently. */
function KindWord({ kind }: KindWordProps) {
  const dev = useDevTools();

  return (
    <span className="w-24 shrink-0 text-ink-muted text-xs">
      {kindWord(kind, dev)}
    </span>
  );
}
