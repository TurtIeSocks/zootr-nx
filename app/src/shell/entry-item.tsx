import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";
import { useLogsDot } from "@/lib/logs/attention";
import { type Entry, ownPane } from "@/lib/nav";
import { Groups } from "@/shell/groups";
import { SectionItem } from "@/shell/section-item";
import { TabItem } from "@/shell/tab-item";
import { useDraft } from "@/stores/draft";
import { usePinCount } from "@/stores/scope-drift";

/** One sidebar entry: a tab, an own pane, or the schema's groups. */
export function EntryItem({ entry }: { entry: Entry }) {
  if (entry === "groups") return <Groups />;

  if (entry === "hairline")
    return <hr className="mx-2 my-1.5 h-px border-0 bg-line" />;

  if ("tab" in entry) return <TabItem {...entry} />;

  const pane = ownPane(entry.section);

  if (!pane) return null;

  const [section, label, icon] = pane;

  return (
    <SectionItem section={section} label={label} icon={icon}>
      {section === "plando" && <PlandoOn />}
      {section === "locations" && <ExcludedOn />}
      {section === "logs" && <LogsDot />}
    </SectionItem>
  );
}

/** How many checks the next seed pins, when it pins any. */
function PlandoOn() {
  const pins = usePinCount();

  return (
    pins > 0 && (
      <Tip focusable tip={`${pins} pinned`}>
        <Badge variant="info">{pins}</Badge>
      </Tip>
    )
  );
}

/** How many checks the next seed's list leaves to filler, when it does. */
function ExcludedOn() {
  const n = useDraft((s) => s.config.exclude.length);

  return (
    n > 0 && (
      <Tip focusable tip={`${n} excluded`}>
        <Badge variant="info">{n}</Badge>
      </Tip>
    )
  );
}

/** A red dot on Logs while an error line is newer than the page showed. */
function LogsDot() {
  const fresh = useLogsDot();

  return (
    fresh && (
      <span
        role="img"
        aria-label="new errors"
        className="inline-block size-1.5 shrink-0 rounded-full bg-danger"
      />
    )
  );
}
