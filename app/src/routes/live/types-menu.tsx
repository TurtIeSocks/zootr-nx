import { HiddenMenu } from "@/components/log-view/hidden-menu";
import { kindKey, withHidden } from "@/lib/live/rows";
import { useLive } from "@/stores/live";
import { useUi } from "@/stores/ui";

/** Picks which kinds of value the log shows. */
export function TypesMenu() {
  // The kinds are worked out once, in the selector, and come back as a
  // string: a new row of a kind already seen leaves the menu as it was.
  const seen = useLive((s) => kindKey(s.items));
  const [hidden, setHidden] = useUi.usePath("live.hiddenKinds");

  const kinds = withHidden(seen, hidden);

  return (
    <HiddenMenu
      label="Types"
      heading="Show These Types"
      options={kinds}
      hidden={hidden}
      onHiddenChange={setHidden}
      disabled={kinds.length === 0}
      className="max-h-80 overflow-y-auto"
      itemClassName="font-mono text-xs"
    />
  );
}
