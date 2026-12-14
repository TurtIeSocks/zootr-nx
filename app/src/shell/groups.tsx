import { ChangedDot } from "@/components/ui/badge";
import { groupIcon } from "@/lib/nav";
import { SectionItem } from "@/shell/section-item";
import { useConfig } from "@/stores/config";
import { useRoute } from "@/stores/route";
import { useGroupChanged, useGroupDrifted } from "@/stores/scope-drift";

/** The schema's groups in order, each marked when it holds a change. */
export function Groups() {
  const groups = useConfig((s) => s.groups);

  return groups.map((g) => <GroupItem key={g.name} name={g.name} />);
}

/** A group's item, with a gold dot while it holds a change: from the base
 * game in the defaults, since the seed in a run that has one, never in a run
 * that hasn't. */
function GroupItem({ name }: { name: string }) {
  const run = useRoute((s) => s.run);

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
