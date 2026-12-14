import { useLayoutEffect, useMemo } from "react";
import type { PlandoCheck, PlandoOptions } from "@/bindings";
import { Button } from "@/components/ui/button";
import { itemLabels, place, unplace } from "@/lib/plando";
import { useRequest } from "@/lib/request";
import { useSaveDraft } from "@/lib/use-save-config";
import { PlandoItemField } from "@/routes/settings/plando-item-field";
import { useShell } from "@/stores/shell";

/** Props for {@link PinItem}. */
interface PinItemProps {
  check: PlandoCheck;
  /** The pinned item's name, if any. */
  current: string | undefined;
  options: PlandoOptions;
}

/** The item typed for the check, kept in the shell store while the picker
 * is drawn. */
const ITEM = "settings.plando.pin.item";

/** The item picker for one check, Pin, and Unpin once pinned. */
export function PinItem({ check, current, options }: PinItemProps) {
  const store = useSaveDraft();

  const items = useMemo(() => itemLabels(options.items), [options]);

  const pin = () => {
    const typed = useShell.getState().settings?.plando?.pin?.item ?? "";
    const actor = items.get(typed.trim())?.actor;
    if (actor) void store(place(check.hash, actor));
  };

  // Starts as the pinned item, and is forgotten with the picker.
  // biome-ignore lint/correctness/useExhaustiveDependencies: seeds once, as the picker opens: `current` follows each pin made here
  useLayoutEffect(() => {
    useShell.setPath(ITEM, current ?? "");
    return () => useShell.setPath("settings.plando.pin", undefined);
  }, []);

  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex gap-2">
        <PinField items={items} onEnter={pin} />
        <PinButton items={items} current={current} onClick={pin} />
        {current !== undefined && (
          <UnpinButton
            onClick={() => {
              useShell.setPath(ITEM, "");
              void store(unplace(check.hash));
            }}
          />
        )}
      </div>
      <PinNote items={items} />
    </div>
  );
}

/** The field the item is typed in. Subscribes to it. */
function PinField({
  items,
  onEnter,
}: {
  items: ReturnType<typeof itemLabels>;
  onEnter: () => void;
}) {
  const item = useShell((s) => s.settings?.plando?.pin?.item ?? "");

  return (
    <PlandoItemField
      items={items}
      value={item}
      onChange={(next) => useShell.setPath(ITEM, next)}
      onEnter={onEnter}
    />
  );
}

/** Says when what's typed isn't an item the pool holds. Subscribes to it. */
function PinNote({ items }: { items: ReturnType<typeof itemLabels> }) {
  const item = useShell((s) => s.settings?.plando?.pin?.item ?? "");

  return (
    item.trim() &&
    !items.get(item.trim()) && (
      <p className="text-ink-muted text-xs">
        Not an item the pool holds. Pick one from the list
      </p>
    )
  );
}

/** Props for {@link PinButton}. */
interface PinButtonProps {
  items: ReturnType<typeof itemLabels>;
  /** The pinned item's name, if any. */
  current: string | undefined;
  onClick: () => void;
}

/** Pins the item typed, once it is one the pool holds and not the one
 * pinned. Subscribes to it and to the request, which holds it off. */
function PinButton({ items, current, onClick }: PinButtonProps) {
  const disabled = useShell((s) => {
    const item = s.settings?.plando?.pin?.item ?? "";
    return !items.get(item.trim())?.actor || item.trim() === current;
  });

  const { busy } = useRequest();

  return (
    <Button variant="secondary" disabled={busy || disabled} onClick={onClick}>
      Pin
    </Button>
  );
}

/** Takes the pin off. Subscribes to the request, which holds it off. */
function UnpinButton({ onClick }: { onClick: () => void }) {
  const { busy } = useRequest();

  return (
    <Button variant="ghost" disabled={busy} onClick={onClick}>
      Unpin
    </Button>
  );
}
