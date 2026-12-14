import type { ReactNode } from "react";
import { Page } from "@/components/page-header";
import { TargetsPane } from "@/features/targets";
import { RequestProvider } from "@/lib/request-provider";
import { AppSettings } from "@/routes/settings/app-settings";
import { Audio } from "@/routes/settings/audio";
import { Colors } from "@/routes/settings/colors";
import { DriftBar } from "@/routes/settings/drift-bar";
import { GroupPage } from "@/routes/settings/group-page";
import { LocationsPane } from "@/routes/settings/locations-pane";
import { Logs } from "@/routes/settings/logs";
import { ModsPane } from "@/routes/settings/mods-pane";
import { PlandoPane } from "@/routes/settings/plando-pane";
import { ScopeBanner } from "@/routes/settings/scope-banner";
import { useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";

/** A settings group's page, or one of the app's panes, in the page frame. */
export function Settings() {
  const section = useRoute((s) => s.section);

  if (section === "logs") return <Logs />;

  return (
    <Page wide={WIDE.has(section)}>
      {OWN.has(section) ? (
        PANES[section]
      ) : (
        <Scoped editable={EDITABLE.has(section)}>
          {PANES[section] ?? <Group group={section} />}
        </Scoped>
      )}
      <DriftBar />
    </Page>
  );
}

/** The app's own panes, which no playthrough's scope reaches. */
const OWN = new Set(["settings", "targets"]);

/** Cosmetics, which a started run can still change. */
const EDITABLE = new Set(["colors", "audio"]);

/** Props for {@link Scoped}. */
interface ScopedProps {
  /** The pane stays editable in a started run. */
  editable: boolean;
  children: ReactNode;
}

/** A Randomizer or Cosmetics page under its scope banner. In a started
 * run the page is read-only: its rows stay readable, their controls dim
 * and go inert. */
function Scoped({ editable, children }: ScopedProps) {
  return (
    <>
      <ScopeBanner editable={editable} />
      <LockedRows editable={editable}>{children}</LockedRows>
    </>
  );
}

/** The page's rows, inert and dimmed in a started run unless the pane stays
 * editable. Subscribes to whether the run has started. */
function LockedRows({ editable, children }: ScopedProps) {
  const run = useRoute((s) => s.run);
  const locked = useRuns(
    (s) => s.rows.find((r) => r.run.id === run)?.state === "started",
  );

  return locked && !editable ? (
    <div
      data-testid="locked-rows"
      inert
      className="flex flex-col gap-5 [&_button]:opacity-55 [&_input]:opacity-55 [&_[role=switch]]:opacity-55 [&_[role=combobox]]:opacity-55"
    >
      {children}
    </div>
  ) : (
    children
  );
}

/** Panes that take the window's whole width: the plando map and its
 * drawer want the room. */
const WIDE = new Set(["plando"]);

/** The app's own panes, by section. Any other section is a schema group. */
const PANES: Partial<Record<string, ReactNode>> = {
  settings: <AppSettings />,
  targets: <TargetsPane />,
  plando: <PlandoPane />,
  locations: <LocationsPane />,
  mods: <ModsPane />,
  colors: <Colors />,
  audio: <Audio />,
};

/** Props for {@link Group}. */
interface GroupProps {
  /** The schema group to show. */
  group: string;
}

/** A schema group's page. */
function Group({ group }: GroupProps) {
  return (
    <RequestProvider>
      <GroupPage group={group} />
    </RequestProvider>
  );
}
