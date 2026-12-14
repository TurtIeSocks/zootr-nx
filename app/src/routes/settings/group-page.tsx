import { memo } from "react";
import type { SettingDef } from "@/bindings";
import { AllNone, Checklist, ChecklistItem } from "@/components/checklist";
import { Fold } from "@/components/fold";
import { PageHeader } from "@/components/page-header";
import { ApBadge, ExperimentalBadge, UntestedBadge } from "@/components/row";
import { divided } from "@/components/styles";
import { FirstRunBanner } from "@/features/onboarding";
import { GROUP_HELP } from "@/lib/help-topics";
import { ROLLED_GROUPS } from "@/lib/randomize";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import {
  apMark,
  controlId,
  lockedBy,
  untested,
  useLockedBy,
} from "@/lib/setting";
import { isOn, type Patch, setToggles, tally } from "@/lib/settings";
import { cn } from "@/lib/utils";
import { LockedBy } from "@/routes/settings/locked-by";
import { RandomizeButton } from "@/routes/settings/randomize-button";
import { ResetButton } from "@/routes/settings/reset-button";
import { SettingRow } from "@/routes/settings/setting-row";
import { StartInventory } from "@/routes/settings/start-inventory";
import { useConfig, useDevTools } from "@/stores/config";
import { changeDraft, draftNow, useDraft } from "@/stores/draft";
import { useDrifted } from "@/stores/scope-drift";

/** Props for {@link GroupPage}. */
export interface GroupPageProps {
  /** The schema group to show. */
  group: string;
}

/** One schema group, top to bottom: a starting inventory's grid, then each
 * section of its settings, a checklist or a card of rows, in the order its
 * settings first reach them. Call it inside a request, which the header's
 * reset runs in. */
export function GroupPage({ group }: GroupPageProps) {
  return (
    <>
      <PageHeader
        title={group}
        help={GROUP_HELP[group]}
        actions={
          <>
            {ROLLED_GROUPS.includes(group) && <RandomizeButton />}
            <ResetGroup group={group} />
          </>
        }
      />
      <FirstRunBanner />
      <Grids group={group} />
      <Sections group={group} />
    </>
  );
}

/** Props for the parts of a group's page. */
interface GroupProps {
  /** The schema group to show. */
  group: string;
}

/** The settings of `group` the page shows: the experimental ones only with
 * developer tools on. */
function useGroupDefs(group: string) {
  const schema = useConfig((s) => s.schema);

  const devTools = useDevTools();

  return schema.filter(
    (d) => d.group === group && (devTools || !d.experimental),
  );
}

/** The header's reset over the group's settings. Subscribes to the schema
 * and developer tools. */
function ResetGroup({ group }: GroupProps) {
  return <ResetButton defs={useGroupDefs(group)} />;
}

/** The group's starting inventory grids. Subscribes to the schema and
 * developer tools. */
function Grids({ group }: GroupProps) {
  const defs = useGroupDefs(group);

  return defs
    .filter((d) => d.kind.type === "inventory")
    .map((d) => <StartInventory key={d.id} def={d} />);
}

/** The group's sections, each a checklist or a card of rows. Subscribes to
 * the schema and developer tools. */
function Sections({ group }: GroupProps) {
  const rest = useGroupDefs(group).filter((d) => d.kind.type !== "inventory");

  return [...new Set(rest.map((d) => d.section))].map((title) => {
    const inside = rest.filter((d) => d.section === title);
    const props = { id: `${group}/${title}`, defs: inside };
    return inside.every(listed) ? (
      <Subgroup key={title} title={title} {...props} />
    ) : (
      <Rows key={title} title={title} {...props} />
    );
  });
}

/** Whether a setting is listed in its section's checklist, not a row. */
const listed = (d: SettingDef) => d.list && d.kind.type === "toggle";

/** Props for the sections. */
interface DefsProps {
  defs: SettingDef[];
}

/** Whether a patch changes nothing. */
const empty = (patch: Patch) => Object.keys(patch).length === 0;

/** Props for {@link Rows} and {@link Subgroup}. */
interface SectionProps extends DefsProps {
  /** Keys whether it's open. */
  id: string;
  title: string;
}

/** A section's description and count, kept up to date. */
const useHeader = (defs: SettingDef[]) => ({
  description: defs[0]?.section_about,
  meta: useDraft((s) => tally(defs, s.config.settings, s.schema)),
});

/** What All and None do over a section's toggles: whether each would
 * change any, kept up to date, and the change itself, read at the click. */
function useAllNone(defs: SettingDef[]) {
  const { run } = useRequest();

  const patch = (on: boolean) => {
    const { schema } = useConfig.getState();
    return setToggles(defs, schema, draftNow().settings, on);
  };

  const all = useDraft(
    (s) => !empty(setToggles(defs, s.schema, s.config.settings, true)),
  );
  const none = useDraft(
    (s) => !empty(setToggles(defs, s.schema, s.config.settings, false)),
  );

  return {
    would: (on: boolean) => (on ? all : none),
    onPick: (on: boolean) => run(() => changeDraft(patch(on))),
  };
}

/** A section's settings, one row each, with All and None while it holds
 * toggles. */
function Rows({ id, title, defs }: SectionProps) {
  const toggles = defs.some((d) => d.kind.type === "toggle");

  return (
    <Fold id={id} title={title} {...useHeader(defs)}>
      {toggles && <SectionAllNone of={title} defs={defs} />}
      <div className={cn("px-1 pb-1", divided)}>
        {defs.map((d) => (
          <SettingRow key={d.id} def={d} />
        ))}
      </div>
    </Fold>
  );
}

/** A section's All and None. Subscribes to whether each would change any
 * of its toggles. */
function SectionAllNone({ of, defs }: DefsProps & { of: string }) {
  return <AllNone of={of} {...useAllNone(defs)} />;
}

/** A section's toggles as one checklist, whose changes save one at a time.
 * An item's description that every item shares is left out. */
function Subgroup(props: SectionProps) {
  return (
    <RequestProvider>
      <SubgroupList {...props} />
    </RequestProvider>
  );
}

/** The settings locking any of `defs` on, each once, by id: a string, so
 * it changes only when the parents do. */
const useLockingIds = (defs: SettingDef[]) =>
  useDraft((s) =>
    [
      ...new Set(
        defs.flatMap((d) => lockedBy(d, s.schema, s.config.settings)?.id ?? []),
      ),
    ].join(" "),
  );

/** Why a section's items are locked on, a line for each parent. */
function LockedNotes({ defs }: DefsProps) {
  const ids = useLockingIds(defs);

  const schema = useConfig((s) => s.schema);

  if (!ids) return null;

  return ids.split(" ").map((id) => {
    const parent = schema.find((d) => d.id === id);
    return parent && <LockedBy key={id} parent={parent} />;
  });
}

/** The checklist of a section, inside its request. */
function SubgroupList({ id, title, defs }: SectionProps) {
  const header = useHeader(defs);

  const shared = new Set(defs.map((d) => d.description)).size === 1;

  return (
    <Checklist
      id={id}
      title={title}
      {...header}
      allNone={useAllNone(defs)}
      note={<LockedNotes defs={defs} />}
    >
      {defs.map((d) => (
        <SettingItem key={d.id} def={d} bare={shared} />
      ))}
    </Checklist>
  );
}

/** Props for {@link SettingItem}. */
interface SettingItemProps {
  def: SettingDef;
  /** Leaves its description out: every item of the list shares it. */
  bare: boolean;
}

/** One setting of a checklist, reading its own state, so a change redraws
 * only the items it changes. */
const SettingItem = memo(function SettingItem({ def, bare }: SettingItemProps) {
  const { run } = useRequest();
  const on = useDraft((s) => isOn(def, s.config.settings, s.schema));
  const locked = useLockedBy(def) !== undefined;
  const changed = useDrifted(def.id);

  const [isUntested, description] = untested(def.description);

  return (
    <ChecklistItem
      control={controlId(def)}
      label={def.label}
      description={bare ? undefined : description || undefined}
      tags={
        <>
          {isUntested && <UntestedBadge />}
          {def.experimental && <ExperimentalBadge />}
          <ApBadge mark={apMark(def.archipelago)} />
        </>
      }
      on={on}
      changed={changed}
      locked={locked}
      onChange={(on) => run(() => changeDraft({ [def.id]: on }))}
    />
  );
});
