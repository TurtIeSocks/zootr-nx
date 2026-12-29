import { useState } from "react";
import { Card } from "@/components/card";
import { PageHeader } from "@/components/page-header";
import { Row } from "@/components/row";
import { SettingsSection } from "@/components/settings-section";
import { Input } from "@/components/ui/input";
import { GameDump } from "@/features/targets";
import { APP_FIELDS, EDITOR_FIELD } from "@/lib/app-fields";
import { useRequestState } from "@/lib/request";
import { SwitchRow } from "@/routes/settings/switch-row";
import { saveConfig, useConfig } from "@/stores/config";

/** The app's own settings, apart from the randomizer's. Each path field
 * starts again when its path is saved. */
export function AppSettings() {
  return (
    <>
      <PageHeader title="Settings" />
      <Card>
        <div className="flex flex-col gap-4 p-4">
          <KeyedGameDump />
        </div>
      </Card>
      <GameAssets />
      <UpdateCheck />
      <QuickReports />
      <DevTools />
      <EditorCommand />
    </>
  );
}

/** The game dump field, started again when the dump's path is saved.
 * Subscribes to the dump's path. */
function KeyedGameDump() {
  const game = useConfig((s) => s.config.game);

  return <GameDump key={game} />;
}

/** Whether the item tracker draws its icons from the dump. Off until the
 * person turns it on, since zootr-nx ships none of the game's art. Needs a
 * dump, and says so while there's none. */
function GameAssets() {
  const checked = useConfig((s) => s.config.game_assets);
  const dump = useConfig((s) => s.config.game !== null);

  return (
    <SwitchRow
      field={APP_FIELDS.gameAssets}
      checked={checked}
      change={(on) => ({ game_assets: on })}
      blocked={dump ? undefined : "Set the game dump first"}
    />
  );
}

/** Whether two left stick clicks save a report of the running game. */
function QuickReports() {
  const checked = useConfig((s) => s.config.quick_reports);

  return (
    <SwitchRow
      field={APP_FIELDS.quickReports}
      checked={checked}
      change={(on) => ({ quick_reports: on })}
    />
  );
}

/** Shows or hides everything only developers need. */
function DevTools() {
  const checked = useConfig((s) => s.config.dev_tools);

  return (
    <SwitchRow
      field={APP_FIELDS.devTools}
      checked={checked}
      change={(on) => ({ dev_tools: on })}
    />
  );
}

/** The command the map's dev mode opens a logic file with, saved when the
 * field loses focus or on Enter. Shown with developer tools on. */
function EditorCommand() {
  const devTools = useConfig((s) => s.config.dev_tools);
  const saved = useConfig((s) => s.config.editor);

  const save = useRequestState();

  const [draft, setDraft] = useState<string | null>(null);

  if (!devTools) return null;

  const commit = () => {
    if (draft === null || draft === saved) return setDraft(null);
    save.run(async () => {
      await saveConfig({ editor: draft.trim() });
      setDraft(null);
    });
  };

  return (
    <SettingsSection>
      <Row {...EDITOR_FIELD}>
        <Input
          id={EDITOR_FIELD.id}
          className="w-64 font-mono text-xs"
          placeholder="code -g {path}:{line}"
          value={draft ?? saved}
          disabled={save.busy}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => e.key === "Enter" && commit()}
        />
      </Row>
    </SettingsSection>
  );
}

/** Whether the app asks GitHub for a newer release. */
function UpdateCheck() {
  const off = useConfig((s) => s.config.no_update_check);

  return (
    <SwitchRow
      field={APP_FIELDS.updateCheck}
      checked={!off}
      change={(on) => ({ no_update_check: !on })}
    />
  );
}
