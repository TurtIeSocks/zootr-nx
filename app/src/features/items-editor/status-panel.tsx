import type { Edit, Info, StatusField } from "@/bindings";
import { Card } from "@/components/card";
import { GROUPS } from "./layout";
import { StagedInput } from "./staged-input";

/** Props for {@link StatusPanel} and {@link StatusInput}. */
interface CommitProps {
  onCommit: (edit: Edit) => Promise<void>;
}

/** Props for {@link StatusPanel}. */
interface StatusPanelProps extends CommitProps {
  fields: StatusField[];
}

/** Every Status field the view holds, by group. */
export function StatusPanel({ fields, onCommit }: StatusPanelProps) {
  return (
    <Card>
      <div className="grid grid-cols-[repeat(auto-fill,minmax(11rem,1fr))] gap-x-4 gap-y-3 p-4">
        {GROUPS.flatMap((group) =>
          fields
            .filter((f) => f.group === group)
            .map((f) => (
              <StatusInput key={f.hash} field={f} onCommit={onCommit} />
            )),
        )}
      </div>
    </Card>
  );
}

/** One Status field, shown in its own units: hearts for quarter hearts. */
function StatusInput({
  field,
  onCommit,
}: CommitProps & { field: StatusField }) {
  const per = field.per;
  const shown =
    per > 1 && field.value !== ""
      ? String(Number(field.value) / per)
      : field.value;
  const info: Info = {
    kind: per > 1 ? "Float" : "Int",
    input: field.input,
    choices: field.choices.map((c) => c.value),
    default: null,
  };
  const labels = Object.fromEntries(
    field.choices.map((c) => [c.value, c.label]),
  );
  const max = field.max !== null ? field.max / per : null;

  return (
    <div className="flex flex-col gap-1 text-[13px]">
      <span className="text-ink-muted text-xs">{field.label}</span>
      <StagedInput
        info={info}
        value={shown}
        label={field.label}
        labels={labels}
        onCommit={(v) =>
          onCommit({
            hash: field.hash,
            index: 0,
            value:
              per > 1 && field.input === "number"
                ? String(Math.round(Number(v) * per))
                : v,
          })
        }
        note={
          field.warn ? (
            <span className="text-gold-ink text-xs">{field.warn}</span>
          ) : max !== null && field.input === "number" ? (
            <span className="text-ink-faint text-xs">Up to {max}</span>
          ) : null
        }
      />
    </div>
  );
}
