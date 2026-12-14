import { ChevronDown, ChevronRight, TriangleAlert } from "lucide-react";
import type { FlagGroup, FlagsView } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { Callout } from "@/components/callout";
import { Card } from "@/components/card";
import { NativeSelect } from "@/components/native-select";
import { SearchInput } from "@/components/search-input";
import { divided } from "@/components/styles";
import { CheckboxField } from "@/components/toggle-field";
import { cn } from "@/lib/utils";
import { kindOptions, kindWord } from "@/routes/save/flag-kinds";
import { FlagRow } from "@/routes/save/flag-row";
import { useDevTools } from "@/stores/config";
import { useUi } from "@/stores/ui";

/** Rows an open group adds with each Show more, as Rust pages them. */
const PAGE = 200;

/** Props for {@link FlagsTab}. */
interface FlagsTabProps {
  view: FlagsView;
}

/** Every value in the save, grouped by name and filtered. */
export function FlagsTab({ view }: FlagsTabProps) {
  return (
    <div className="flex flex-col gap-3">
      <Callout tone="gold" icon={TriangleAlert}>
        Flags go straight into the save, unchecked. A wrong value can stall a
        quest, so change only what you know.
      </Callout>
      <div className="flex items-center gap-3">
        <FlagSearch />
        <TypeSelect kinds={view.kinds} />
        <FlagToggle field="changed" label="Changed" />
        <FlagToggle field="staged" label="Staged" />
      </div>
      {view.groups.length === 0 ? (
        <p className="text-ink-muted text-xs">Nothing matches</p>
      ) : (
        <Card>
          <div className={cn("flex flex-col", divided)}>
            {view.groups.map((g) => (
              <Group key={g.name} group={g} />
            ))}
          </div>
        </Card>
      )}
    </div>
  );
}

/** Opens or closes a group, or shows a page more of it. */
const setOpen = (name: string, rows: number | null) =>
  useUi.setPath("save.flags.open", (open) => {
    const { [name]: _, ...rest } = open;
    return rows === null ? rest : { ...rest, [name]: rows };
  });

/** A group's header, and its rows when open. */
function Group({ group }: { group: FlagGroup }) {
  const Chevron = group.open ? ChevronDown : ChevronRight;
  const shown = group.rows.length;

  return (
    <div className="relative">
      <button
        type="button"
        aria-expanded={group.open}
        className="flex w-full items-center gap-2 px-3 py-2 text-left text-[13px] hover:bg-surface-sunken"
        onClick={() => setOpen(group.name, group.open ? null : PAGE)}
      >
        <Chevron className="size-3.5 text-ink-muted" />
        <span className="flex-1 font-medium">{group.name}</span>
        <span className="text-ink-muted text-xs">
          {group.changed === group.count
            ? `${group.count.toLocaleString()} changed`
            : group.count.toLocaleString() +
              (group.changed > 0 ? ` (${group.changed} changed)` : "")}
        </span>
      </button>
      {group.open && (
        <div className="flex flex-col pb-2">
          {group.rows.map((r) => (
            <FlagRow key={r.hash} row={r} />
          ))}
          {shown < group.count && (
            <div className="px-9 pt-1">
              <GhostButton onClick={() => setOpen(group.name, shown + PAGE)}>
                {shown.toLocaleString()} of {group.count.toLocaleString()}{" "}
                shown. Show more
              </GhostButton>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

/** Filters the flags by name, hash or label. */
function FlagSearch() {
  const [search, setSearch] = useUi.usePath("save.flags.search");

  return (
    <SearchInput
      label="Filter flags by name, hash or label"
      boxClassName="flex-1"
      value={search}
      onChange={setSearch}
    />
  );
}

/** Props for {@link TypeSelect}. */
interface TypeSelectProps {
  kinds: string[];
}

/** Picks the type of value to show. Subscribes to the first type picked and
 * to dev tools, which name types differently. */
function TypeSelect({ kinds }: TypeSelectProps) {
  const first = useUi((s) => s.save.flags.kinds[0]);

  const dev = useDevTools();

  const options = kindOptions(kinds, dev);
  const word = first && kindWord(first, dev);

  return (
    <NativeSelect
      aria-label="Type"
      className="w-32"
      value={word ?? ""}
      onChange={(e) =>
        useUi.setPath(
          "save.flags.kinds",
          options.find((o) => o.word === e.target.value)?.kinds ?? [],
        )
      }
    >
      <option value="">Every Type</option>
      {options.map((o) => (
        <option key={o.word} value={o.word}>
          {o.word}
        </option>
      ))}
    </NativeSelect>
  );
}

/** Props for {@link FlagToggle}. */
interface FlagToggleProps {
  field: "changed" | "staged";
  label: string;
}

/** Shows only the values `field` says apply. */
function FlagToggle({ field, label }: FlagToggleProps) {
  const [on, setOn] = useUi.usePath(`save.flags.${field}`);

  return (
    <CheckboxField
      label={label}
      checked={on}
      onChange={setOn}
      className="gap-1.5"
    />
  );
}
