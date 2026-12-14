import { useMemo, useState } from "react";
import type { PlandoCheck, PlandoOptions } from "@/bindings";
import { Button } from "@/components/ui/button";
import { itemLabels, place, unplace } from "@/lib/plando";
import { useRequest } from "@/lib/request";
import { useSaveDraft } from "@/lib/use-save-config";
import { PlandoItemField } from "@/routes/settings/plando-item-field";

/** Props for {@link PinItem}. */
interface PinItemProps {
  check: PlandoCheck;
  /** The pinned item's name, if any. */
  current: string | undefined;
  options: PlandoOptions;
}

/** The item picker for one check, Pin, and Unpin once pinned. */
export function PinItem({ check, current, options }: PinItemProps) {
  const store = useSaveDraft();

  // biome-ignore lint/plugin: the field writes it and the pin button and the hint read it, siblings under this one
  const [item, setItem] = useState(current ?? "");

  const items = useMemo(() => itemLabels(options.items), [options]);

  const actor = items.get(item.trim())?.actor;
  const pin = () => {
    if (actor) void store(place(check.hash, actor));
  };

  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex gap-2">
        <PlandoItemField
          items={items}
          value={item}
          onChange={setItem}
          onEnter={pin}
        />
        <PinButton disabled={!actor || item.trim() === current} onClick={pin} />
        {current !== undefined && (
          <UnpinButton
            onClick={() => {
              setItem("");
              void store(unplace(check.hash));
            }}
          />
        )}
      </div>
      {item.trim() && !actor && (
        <p className="text-ink-muted text-xs">
          Not an item the pool holds. Pick one from the list
        </p>
      )}
    </div>
  );
}

/** Props for {@link PinButton} and {@link UnpinButton}. */
interface PinButtonProps {
  /** The pin can't be made now. */
  disabled?: boolean;
  onClick: () => void;
}

/** Pins the item picked. Subscribes to the request, which holds it off. */
function PinButton({ disabled, onClick }: PinButtonProps) {
  const { busy } = useRequest();

  return (
    <Button variant="secondary" disabled={busy || disabled} onClick={onClick}>
      Pin
    </Button>
  );
}

/** Takes the pin off. Subscribes to the request, which holds it off. */
function UnpinButton({ onClick }: PinButtonProps) {
  const { busy } = useRequest();

  return (
    <Button variant="ghost" disabled={busy} onClick={onClick}>
      Unpin
    </Button>
  );
}
