import { Heart } from "lucide-react";
import { useMemo } from "react";
import { Choice } from "@/features/runs/choice";
import { Hint } from "@/features/runs/hint";
import { Pick } from "@/features/runs/pick";
import { changesFromBase, changeWords } from "@/features/runs/source-counts";
import type { Start, StartKind } from "@/features/runs/start";
import { useConfig } from "@/stores/config";

/** Props for {@link FavoriteChoice}. */
interface FavoriteChoiceProps {
  picked: StartKind;
  /** The favorite's name picked. */
  favorite: string;
  onChange: (patch: Partial<Start>) => void;
}

/** The favorite row, off while none is saved, with the favorite to start
 * from. Subscribes to the favorites. */
export function FavoriteChoice({
  picked,
  favorite,
  onChange,
}: FavoriteChoiceProps) {
  const favorites = useConfig((s) => s.config.favorites);

  return (
    <Choice
      kind="favorite"
      picked={picked}
      icon={Heart}
      label="A favorite"
      line={favorites.length ? "Saved settings you reuse" : "None saved yet"}
      disabled={favorites.length === 0}
    >
      <FavoritePick
        value={favorite}
        onChange={(favorite) => onChange({ favorite })}
      />
      <Hint />
    </Choice>
  );
}

/** The favorites to pick from, each with its count of changes. Subscribes to
 * the favorites and the schema they are priced by. */
function FavoritePick({
  value,
  onChange,
}: {
  value: string;
  onChange: (name: string) => void;
}) {
  const favorites = useConfig((s) => s.config.favorites);
  const schema = useConfig((s) => s.schema);

  const options = useMemo(
    () =>
      favorites.map((f) => ({
        value: f.name,
        text: `${f.name} · ${changeWords(changesFromBase(schema, f))}`,
      })),
    [schema, favorites],
  );

  return (
    <Pick
      label="Favorite"
      value={value}
      onChange={onChange}
      options={options}
    />
  );
}
