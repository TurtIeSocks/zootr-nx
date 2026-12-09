import type { ReactNode } from "react";
import { AudioPane } from "@/audio/audio-pane";
import { ColorsPane } from "@/colors/colors-pane";
import { RequestProvider } from "@/lib/request-provider";
import { LogsView } from "@/logs/logs-view";
import { AppSettings } from "@/settings/app-settings";
import { DriftBar } from "@/settings/drift-bar";
import { GroupPage } from "@/settings/group-page";
import { ModsPane } from "@/settings/mods-pane";
import { PlandoPane } from "@/settings/plando-pane";
import { TargetsPane } from "@/settings/targets-pane";
import { TestPane } from "@/settings/test-pane";
import { Page } from "@/shell/page-header";
import { useConfig } from "@/stores/config";
import { useRoute } from "@/stores/route";

/** A settings group's page, or one of the app's panes, in the page frame. */
export function SettingsView() {
  const [section] = useRoute.usePath("section");
  if (section === "logs") return <LogsView />;
  return (
    <Page wide={WIDE.has(section)}>
      {PANES[section] ?? <Group group={section} />}
      <DriftBar />
    </Page>
  );
}

/** Panes that take the window's whole width: the plando map and its
 * drawer want the room. */
const WIDE = new Set(["plando"]);

/** The app's own panes, by section. Any other section is a schema group. */
const PANES: Partial<Record<string, ReactNode>> = {
  settings: <AppSettings />,
  targets: <TargetsPane />,
  test: <Test />,
  plando: <PlandoPane />,
  mods: <ModsPane />,
  colors: <ColorsPane />,
  audio: <AudioPane />,
};

/** The test setup's form, reset whenever the saved setup changes. */
function Test() {
  const [test] = useConfig.usePath("config.test");
  return <TestPane key={JSON.stringify(test)} />;
}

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
