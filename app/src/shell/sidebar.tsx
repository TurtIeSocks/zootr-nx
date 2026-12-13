import { Globe, type LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { Tip } from "@/components/tip";
import { Badge, ChangedDot } from "@/components/ui/badge";
import { MAC } from "@/lib/platform";
import { cn } from "@/lib/utils";
import { useLogsDot } from "@/logs/attention";
import { usePendingCount } from "@/save/tabs";
import { useTargetsEdited } from "@/settings/targets-cards";
import { AppMenu } from "@/shell/app-menu";
import { SidebarFoot } from "@/shell/foot";
import { useMode } from "@/shell/hooks";
import {
  type Block,
  type Entry,
  groupIcon,
  ownPane,
  type Section,
  SIDEBAR,
  TAB_ICONS,
  type Tab,
  tabLabel,
} from "@/shell/nav";
import { RunHeader } from "@/shell/run-header";
import { LiveDot } from "@/shell/status-pill";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { useDraft } from "@/stores/draft";
import { useLive } from "@/stores/live";
import { useRoute } from "@/stores/route";
import {
  useGroupChanged,
  useGroupDrifted,
  usePinCount,
} from "@/stores/scope-drift";
import { openSettings, pageKey, useHasDraft } from "@/stores/shell";

/** Props for {@link NavItem}. */
interface NavItemProps {
  icon: LucideIcon;
  label: string;
  current: boolean;
  onClick: () => void;
  /** Trailing meta: a count, a dot or a badge. */
  children?: ReactNode;
}

function NavItem({
  icon: Icon,
  label,
  current,
  onClick,
  children,
}: NavItemProps) {
  return (
    <button
      type="button"
      aria-current={current ? "page" : undefined}
      onClick={onClick}
      className={cn(
        "flex h-8 w-full cursor-pointer items-center gap-2 rounded-md px-2 text-left font-medium text-[13.5px] text-ink transition-colors duration-(--duration-fast) ease-out hover:bg-sidebar-hover [&>svg]:size-4 [&>svg]:shrink-0 [&>svg]:stroke-[1.75] [&>svg]:text-ink-muted",
        current &&
          "bg-surface shadow-[var(--shadow-xs),0_0_0_1px_var(--line)] hover:bg-surface [&>svg]:text-primary-ink",
      )}
    >
      <Icon />
      <span className="min-w-0 flex-1 truncate">{label}</span>
      {children}
    </button>
  );
}

/** Props for {@link NavGroup}. */
interface NavGroupProps {
  /** Its overline. Without one the items stand on their own. */
  title?: string;
  /** Marks a group of the Global defaults with a globe. */
  global?: boolean;
  children: ReactNode;
}

function NavGroup({ title, global, children }: NavGroupProps) {
  return (
    <div className="mt-4 first:mt-0">
      {title && (
        <p className="type-overline flex items-center gap-1.5 px-2 pb-1.5">
          {global && <Globe aria-hidden className="size-3" />}
          {title}
        </p>
      )}
      {children}
    </div>
  );
}

const meta = "font-[450] text-ink-faint text-xs tabular-nums";

/** Props for {@link TabItem}. */
interface TabItemProps {
  tab: Tab;
  /** Its name and icon where they aren't the tab's own. */
  label?: string;
  icon?: LucideIcon;
}

function TabItem({ tab, label, icon }: TabItemProps) {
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

/** Whether the page under `page` holds an unsaved draft: the Save Editor's
 * and the targets' outlive the page, and the other pages' bars show it
 * while they're open. */
function useDraftOn(page: string) {
  const bar = useHasDraft(page);
  const targets = useTargetsEdited();
  const save = usePendingCount() > 0;
  return (
    bar ||
    (page === pageKey("Settings", "targets") && targets) ||
    (page === pageKey("Save", "") && save)
  );
}

/** A gold dot while the page under `page` holds an unsaved draft. */
function DraftDot({ page }: { page: string }) {
  const held = useDraftOn(page);
  return (
    held && (
      <span role="img" aria-label="unsaved changes">
        <ChangedDot />
      </span>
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

/** The open run's checks done, once it has a seed. */
function ChecksCount() {
  const [id] = useChecks.usePath("id");
  const [done] = useChecks.usePath("done");
  const [total] = useChecks.usePath("total");
  if (id === null) return null;
  return (
    <span className={meta}>
      {done}/{total}
    </span>
  );
}

function LiveState() {
  const [state] = useLive.usePath("status.state");
  return <LiveDot state={state} />;
}

/** Props for {@link SectionItem}. */
interface SectionItemProps {
  section: Section;
  label: string;
  icon: LucideIcon;
  children?: ReactNode;
}

/** A Settings page, current when it's the one showing. */
function SectionItem({ section, label, icon, children }: SectionItemProps) {
  const [tab] = useRoute.usePath("tab");
  const [current] = useRoute.usePath("section");
  return (
    <NavItem
      icon={icon}
      label={label}
      current={tab === "Settings" && current === section}
      onClick={() => openSettings(section)}
    >
      {children}
      <DraftDot page={pageKey("Settings", section)} />
    </NavItem>
  );
}

/** The schema's groups in order, each marked when it holds a change. */
function Groups() {
  const [groups] = useConfig.usePath("groups");
  return groups.map((g) => <GroupItem key={g.name} name={g.name} />);
}

/** A group's item, with a gold dot while it holds a change: from the base
 * game in the defaults, since the seed in a run that has one, never in a run
 * that hasn't. */
function GroupItem({ name }: { name: string }) {
  const [run] = useRoute.usePath("run");
  const sinceSeed = useGroupDrifted(name);
  const fromBase = useGroupChanged(name);
  const drifted = run === null ? fromBase : sinceSeed;
  return (
    <SectionItem section={name} label={name} icon={groupIcon(name)}>
      {drifted && (
        <span role="img" aria-label="changed">
          <ChangedDot />
        </span>
      )}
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

/** A block's key: its title, or its first entry. */
const blockKey = (b: Block) => b.title ?? JSON.stringify(b.entries[0]);

/** What an own pane's item carries beside its name. */
function PaneBadge({ section }: { section: Section }) {
  if (section === "plando") return <PlandoOn />;
  if (section === "locations") return <ExcludedOn />;
  if (section === "logs") return <LogsDot />;
  return null;
}

/** One sidebar entry: a tab, an own pane, or the schema's groups. */
function EntryItem({ entry }: { entry: Entry }) {
  if (entry === "groups") return <Groups />;
  if (entry === "hairline")
    return <hr className="mx-2 my-1.5 h-px border-0 bg-line" />;
  if ("tab" in entry) return <TabItem {...entry} />;
  const pane = ownPane(entry.section);
  if (!pane) return null;
  const [section, label, icon] = pane;
  return (
    <SectionItem section={section} label={label} icon={icon}>
      <PaneBadge section={section} />
    </SectionItem>
  );
}

/** A block of the sidebar, with its title. */
function BlockItems({ block }: { block: Block }) {
  return (
    <NavGroup title={block.title} global={block.global}>
      {block.entries.map((e) => (
        <EntryItem
          key={typeof e === "string" ? e : "tab" in e ? e.tab : e.section}
          entry={e}
        />
      ))}
    </NavGroup>
  );
}

/** The app's only navigation, running the window's full height. */
export function Sidebar() {
  const mode = useMode();
  return (
    <aside className="flex min-h-0 flex-col border-line border-r bg-sidebar">
      <div
        data-tauri-drag-region
        className={cn(
          "flex h-(--titlebar) shrink-0 items-center px-3",
          // Clear of the macOS window buttons; in line with the nav elsewhere.
          MAC && "justify-end",
        )}
      >
        <AppMenu />
      </div>
      <nav
        aria-label="Sidebar"
        className="min-h-0 flex-1 overflow-auto px-2 pt-1 pb-3"
      >
        {mode === "outside" ? null : <RunHeader />}
        {SIDEBAR[mode].map((block) => (
          <BlockItems key={blockKey(block)} block={block} />
        ))}
      </nav>
      <SidebarFoot />
    </aside>
  );
}
