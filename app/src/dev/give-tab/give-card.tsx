import { Gift, Minus, Plus } from "lucide-react";
import { useState } from "react";
import { GhostIconButton } from "@/components/buttons/ghost";
import { NameField } from "@/components/name-field";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { give, giveLabel } from "@/dev/requests";
import { DevCard } from "@/dev/shared/cards";
import { FieldStar, PickRow } from "@/dev/shared/stars";
import { StarredNames } from "@/dev/starred-names";
import { useStars } from "@/dev/stars";
import { useCanSend, useDev } from "@/stores/dev";
import { useUi } from "@/stores/ui";

/** The most Give gives at once. */
const MAX_COUNT = 99;

/** Gives Link an item, as many as the count says, and repeats a recent
 * give in one click. */
export function GiveCard() {
  return (
    <DevCard title="Give" icon={Gift}>
      <div className="flex gap-1.5">
        <GiveSelect />
        <GiveCount />
        <GiveButton />
      </div>
      <StarredNames
        kind="items"
        onPick={(item) => useUi.setPath("dev.give.item", item)}
      />
      <RecentGives />
    </DevCard>
  );
}

/** The item to give, suggested from the game's item names. */
function GiveSelect() {
  const items = useDev((s) => s.options.items);
  const [item, setItem] = useUi.usePath("dev.give.item");

  const stars = useStars("items");

  return (
    <>
      <NameField
        label="Item"
        names={items}
        value={item}
        onChange={setItem}
        first={stars.list}
      />
      <FieldStar kind="items" value={item} names={items} />
    </>
  );
}

/** `n` kept within what Give takes. */
const clamp = (n: number) =>
  Math.min(MAX_COUNT, Math.max(1, Math.round(n) || 1));

/** How many to give, 1 to 99, with a step down and up. The field can be
 * emptied to type a new count, and shows the count again on leaving it. */
function GiveCount() {
  const [count, setCount] = useUi.usePath("dev.give.count");
  const [cleared, setCleared] = useState(false);

  return (
    <div className="flex h-8 shrink-0 items-center rounded-md border border-control-border bg-surface">
      <GhostIconButton
        aria-label="One fewer"
        disabled={count <= 1}
        onClick={() => setCount(clamp(count - 1))}
      >
        <Minus />
      </GhostIconButton>
      <Input
        aria-label="Count"
        type="number"
        min={1}
        max={MAX_COUNT}
        className="h-7 w-9 border-0 px-0 text-center shadow-none [appearance:textfield] focus-visible:ring-0 [&::-webkit-inner-spin-button]:appearance-none"
        value={cleared ? "" : count}
        onChange={(e) => {
          setCleared(e.target.value === "");
          if (e.target.value !== "") setCount(clamp(Number(e.target.value)));
        }}
        onBlur={() => setCleared(false)}
      />
      <GhostIconButton
        aria-label="One more"
        disabled={count >= MAX_COUNT}
        onClick={() => setCount(clamp(count + 1))}
      >
        <Plus />
      </GhostIconButton>
    </div>
  );
}

/** Sends the give, once an item is named and the game can be read. */
function GiveButton() {
  const can = useCanSend();
  const item = useUi((s) => s.dev.give.item);
  const count = useUi((s) => s.dev.give.count);

  return (
    <Button
      disabled={!can || !item.trim()}
      onClick={() => void give(item.trim(), count)}
    >
      Give
    </Button>
  );
}

/** The last gives, each given again with a click. */
function RecentGives() {
  const gives = useUi((s) => s.dev.recent.gives);
  const can = useCanSend();
  if (gives.length === 0) return null;

  return (
    <PickRow title="Recent">
      {gives.map((g) => (
        <Button
          key={giveLabel(g)}
          size="sm"
          variant="secondary"
          aria-label={`Give ${giveLabel(g)} again`}
          disabled={!can}
          onClick={() => void give(g.item, g.count)}
        >
          {giveLabel(g)}
        </Button>
      ))}
    </PickRow>
  );
}
