import { X } from "lucide-react";
import { use } from "react";
import type { PlandoCheck } from "@/bindings";
import { CardHeader, CardNote } from "@/components/card";
import { DataTable } from "@/components/data-table";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { count } from "@/lib/format";
import { unplace } from "@/lib/plando";
import { useRequest } from "@/lib/request";
import { useSaveDraft } from "@/lib/use-save-config";
import { PlandoOptionsContext } from "@/routes/settings/plando-options-context";
import { useSettingLabel } from "@/routes/settings/use-setting-label";
import { useConfig } from "@/stores/config";
import { useDraft } from "@/stores/draft";

/** Where a pinned check sorts: by area then place, unknown ones last. */
const sortKey = (check?: PlandoCheck) =>
  check ? `${check.area}\n${check.place}` : "\uffff";

/** What the plando pins, by area then check. A check these settings don't
 * deal says so. */
export function Placements() {
  return (
    <section className="border-line border-t">
      <PinnedHeader />
      <PinnedBody />
    </section>
  );
}

/** The pins' title and how many there are. Subscribes to the draft's
 * pins. */
function PinnedHeader() {
  const plando = useDraft((s) => s.config.place);

  return (
    <CardHeader
      title="Pinned"
      meta={count(Object.keys(plando).length, "check")}
    />
  );
}

/** The pins as a table, or that there are none. Subscribes to the draft's
 * pins. */
function PinnedBody() {
  const plando = useDraft((s) => s.config.place);
  const { options } = use(PlandoOptionsContext);

  const checks = new Map(options?.checks.map((c) => [c.hash, c]));
  const items = new Map(options?.items.map((i) => [i.actor, i.name]));
  const rows = Object.entries(plando)
    .map(([hash, actor]) => ({
      hash,
      check: checks.get(hash),
      item: items.get(actor) ?? actor,
    }))
    .sort((a, b) => sortKey(a.check).localeCompare(sortKey(b.check)));

  return rows.length === 0 ? (
    <CardNote>Nothing pinned yet. Generate shuffles every check.</CardNote>
  ) : (
    <DataTable
      inset={4}
      bodyClassName="[&_tr:last-child_td]:border-b-0"
      head={
        <>
          <th>Area</th>
          <th>Check</th>
          <th>Vanilla</th>
          <th>Pinned</th>
          <th>
            <span className="sr-only">Remove</span>
          </th>
        </>
      }
    >
      {rows.map(({ hash, check, item }) => (
        <tr key={hash} className="hover:bg-surface-hover">
          <td>{check?.area ?? "—"}</td>
          <CheckCell hash={hash} check={check} read={!!options} />
          <td className="text-ink-muted">{check?.vanilla ?? "—"}</td>
          <td className="font-medium">{item}</td>
          <td className="w-px">
            <RemovePin hash={hash} label={check?.place ?? hash} />
          </td>
        </tr>
      ))}
    </DataTable>
  );
}

/** Props for {@link CheckCell}. */
interface CheckCellProps {
  hash: string;
  check: PlandoCheck | undefined;
  /** The game's checks have been read, so an unknown one is truly not
   * dealt. */
  read: boolean;
}

/** A pinned check's name, with the hash on hover under developer tools and
 * a badge when the settings don't deal it. Subscribes to developer
 * tools. */
function CheckCell({ hash, check, read }: CheckCellProps) {
  const devTools = useConfig((s) => s.config.dev_tools);

  return (
    <Tip tip={devTools && hash}>
      <td>
        {check?.place ?? hash}
        {read && (!check || check.needs) && <NotDealt check={check} />}
      </td>
    </Tip>
  );
}

/** Says a check isn't dealt: which setting would, or that none here does.
 * Subscribes to the settings' labels. */
function NotDealt({ check }: { check: PlandoCheck | undefined }) {
  const setting = useSettingLabel();

  return (
    <Badge variant="gold" className="ml-2">
      {check?.needs
        ? `Needs ${setting(check.needs)}`
        : "Not dealt with these settings"}
    </Badge>
  );
}

/** Takes a pin off its check. Subscribes to the request, which holds it
 * off. */
function RemovePin({ hash, label }: { hash: string; label: string }) {
  const store = useSaveDraft();
  const { busy } = useRequest();

  return (
    <Button
      size="icon-sm"
      variant="ghost"
      aria-label={`Remove ${label}`}
      disabled={busy}
      onClick={() => store(unplace(hash))}
    >
      <X />
    </Button>
  );
}
