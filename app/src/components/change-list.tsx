import { ArrowRight } from "lucide-react";
import { type ReactNode, use } from "react";
import { PANE_OF, type Pane, type PaneChange } from "@/lib/drift";
import type { Change } from "@/lib/settings";
import { useConfig } from "@/stores/config";
import {
  PaneNamesContext,
  type RowProps,
  usePaneNames,
} from "./change-list-names";

/** Props for {@link ChangeList}. */
interface ChangeListProps {
  changes: Change[];
  /** The palettes, pools, tracks, pins and exclusions that differ too, after the
   * settings. */
  panes?: PaneChange[];
}

/** Settings that differ, under their groups in schema order, then the
 * panes' entries under each pane, each as "Name  old → new" with the old
 * value struck through. */
export function ChangeList({ changes, panes = [] }: ChangeListProps) {
  const groups = useConfig((s) => s.groups);

  return (
    <ul className="flex flex-col gap-0.5 text-[12.5px]">
      {groups.flatMap(({ name }) => {
        const mine = changes.filter((c) => c.def.group === name);
        if (mine.length === 0) return [];
        return [
          <Overline key={`group:${name}`}>{name}</Overline>,
          ...mine.map(({ def, before, after }) => (
            <Row key={def.id} label={def.label} before={before} after={after} />
          )),
        ];
      })}
      {panes.length > 0 && (
        <PaneNames changes={panes}>
          <PaneRows changes={panes} />
        </PaneNames>
      )}
    </ul>
  );
}

function Overline({ children }: { children: string }) {
  return <li className="type-overline mt-1.5">{children}</li>;
}

function Row({ label, before, after }: RowProps) {
  return (
    <li className="grid grid-cols-[1fr_auto_14px_auto] items-center gap-1.5 py-[3px]">
      <span>{label}</span>
      <s className="text-ink-muted decoration-ink-faint">{before}</s>
      <ArrowRight aria-label="to" className="size-3 text-ink-faint" />
      <span className="font-medium text-ink">{after}</span>
    </li>
  );
}

/** Each pane's title, in the order the settings list them. */
const PANES: [Pane, string][] = [
  ["colors", "Colors"],
  ["audio", "Audio"],
  ["plando", "Plando"],
  ["locations", "Locations"],
];

/** Names the pane changes for the rows inside it, from their catalogs once
 * those are read. A catalog is read only for a pane that changed. Subscribes
 * to what keys the palette catalog. */
function PaneNames({
  changes,
  children,
}: {
  changes: PaneChange[];
  children: ReactNode;
}) {
  return (
    <PaneNamesContext value={usePaneNames(changes)}>
      {children}
    </PaneNamesContext>
  );
}

/** Each pane's changes under its title, named by id until the catalogs are
 * read. */
function PaneRows({ changes }: { changes: PaneChange[] }) {
  return PANES.flatMap(([pane, title]) => {
    const mine = changes.filter((c) => PANE_OF[c.kind] === pane);
    if (mine.length === 0) return [];
    return [
      <Overline key={`pane:${pane}`}>{title}</Overline>,
      ...mine.map((c) => <NamedRow key={`${c.kind}:${c.key}`} change={c} />),
    ];
  });
}

/** One pane change, in the words the pane around it names it with. */
function NamedRow({ change }: { change: PaneChange }) {
  return <Row {...use(PaneNamesContext)(change)} />;
}
