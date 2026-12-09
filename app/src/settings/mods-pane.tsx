import { Card } from "@/components/card";
import { MOD_FIELDS } from "@/settings/app-fields";
import { ModsList } from "@/settings/mods-list";
import { SwitchRow } from "@/settings/switch-row";
import { PageHeader } from "@/shell/page-header";
import { useDraft } from "@/stores/draft";

/** The mods layered over the next seed, and whether it carries the
 * in-game Randomizer tab: the defaults outside a run, the run's own
 * before its seed starts. */
export function ModsPane() {
  return (
    <>
      <PageHeader title="Mods" defaults />
      <Card>
        <div className="p-4">
          <ModsList />
        </div>
      </Card>
      <RandomizerTab />
    </>
  );
}

/** Whether seeds add the Randomizer tab to the − menu. Saved inverted, so
 * a draft without it keeps the tab. */
function RandomizerTab() {
  const off = useDraft((s) => s.config.no_randomizer_tab);
  return (
    <SwitchRow
      field={MOD_FIELDS.randomizerTab}
      checked={!off}
      change={(on) => ({ no_randomizer_tab: !on })}
    />
  );
}
