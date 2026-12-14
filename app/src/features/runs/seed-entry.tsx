import { useId } from "react";
import { Field } from "@/components/field";
import { Input } from "@/components/ui/input";
import { readShare, seedReadOf, useShareRead } from "@/features/runs/seed-read";
import { changesFromBase, changeWords } from "@/features/runs/source-counts";
import { count } from "@/lib/format";
import { useConfig } from "@/stores/config";

/** Props for {@link SeedEntry}. */
interface SeedEntryProps {
  value: string;
  onChange: (text: string) => void;
  /** What a seed number alone keeps, said under it: where its settings
   * come from. */
  numberNote: string;
}

/** A box for a share string or a seed number, with what it holds under
 * it: a share string's seed, how many settings it changes and how many
 * checks it pins; a number's settings. */
export function SeedEntry({ value, onChange, numberNote }: SeedEntryProps) {
  const schema = useConfig((s) => s.schema);

  const id = useId();

  const read = seedReadOf(value, useShareRead(value));

  const changes =
    read.kind === "code"
      ? changesFromBase(schema, { settings: read.shared.settings })
      : 0;
  const line =
    read.kind === "number"
      ? `Seed ${read.seed} · ${numberNote}`
      : read.kind === "code"
        ? [
            read.shared.seed
              ? `Seed ${read.shared.seed}`
              : "A new seed is drawn",
            `${changeWords(changes)} from the base game`,
            read.shared.pins > 0 && count(read.shared.pins, "pinned check"),
          ]
            .filter(Boolean)
            .join(" · ")
        : undefined;

  return (
    <Field
      id={id}
      label="Share string or seed"
      hint={line ?? "Paste a ZR2- share string, or type a seed number"}
      warn={read.kind === "bad" ? read.error : undefined}
    >
      <Input
        id={id}
        autoFocus
        className="font-mono"
        placeholder="ZR2-… or a whole number"
        value={value}
        onChange={(e) => {
          onChange(e.target.value);
          void readShare(e.target.value);
        }}
      />
    </Field>
  );
}
