import { PageHeader } from "@/components/page-header";
import { MOD_FIELDS } from "@/lib/app-fields";
import { AddModButton } from "@/routes/settings/add-mod-button";
import { ModsHelp } from "@/routes/settings/mods-help";
import { ModsList } from "@/routes/settings/mods-list";
import { SwitchRow } from "@/routes/settings/switch-row";
import { useDraft } from "@/stores/draft";

/** The mods layered over the next seed as a load order, what a mod can
 * change, and whether it carries the in-game Randomizer tab: the defaults
 * outside a run, the run's own before its seed starts. */
export function ModsPane() {
  return (
    <>
      <PageHeader
        title="Mods"
        description="Swap the game's models, textures, sounds and text, under every seed"
        actions={<AddModButton />}
      />
      <ModsList />
      <ModsHelp />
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
