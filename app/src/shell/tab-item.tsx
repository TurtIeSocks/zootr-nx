import type { LucideIcon } from "lucide-react";
import { LiveDot } from "@/components/status-pill";
import { TAB_ICONS, type Tab, tabLabel } from "@/lib/nav";
import { DraftDot } from "@/shell/draft-dot";
import { NavItem } from "@/shell/nav-item";
import { useChecks } from "@/stores/checks";
import { useLive } from "@/stores/live";
import { useRoute } from "@/stores/route";
import { pageKey } from "@/stores/shell";

/** Props for {@link TabItem}. */
interface TabItemProps {
  tab: Tab;
  /** Its name and icon where they aren't the tab's own. */
  label?: string;
  icon?: LucideIcon;
}

/** A tab's item, current while its page shows, with what it carries: the
 * checks done, the live state, an unsaved draft. */
export function TabItem({ tab, label, icon }: TabItemProps) {
  const [current, setTab] = useRoute.usePath("tab");

  return (
    <NavItem
      icon={icon ?? TAB_ICONS[tab]}
      label={label ?? tabLabel(tab)}
      current={current === tab}
      onClick={() => setTab(tab)}
    >
      {tab === "Checks" && <ChecksCount />}
      {tab === "Live" && <LiveState />}
      <DraftDot page={pageKey(tab, "")} />
    </NavItem>
  );
}

const meta = "font-[450] text-ink-faint text-xs tabular-nums";

/** The open run's checks done, once it has a seed. */
function ChecksCount() {
  const id = useChecks((s) => s.id);
  const done = useChecks((s) => s.done);
  const total = useChecks((s) => s.total);

  if (id === null) return null;

  return (
    <span className={meta}>
      {done}/{total}
    </span>
  );
}

/** The live tracker's state, as a dot. */
function LiveState() {
  const state = useLive((s) => s.status.state);

  return <LiveDot state={state} />;
}
