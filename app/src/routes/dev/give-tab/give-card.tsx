import { Gift, Minus, Plus } from "lucide-react";
import { useState } from "react";
import { GhostIconButton } from "@/components/buttons/ghost";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { give, giveLabel } from "@/routes/dev/requests";
import { DevCard } from "@/routes/dev/shared/cards";
import { FieldStar, PickRow, StarredField } from "@/routes/dev/shared/stars";
import { StarredNames } from "@/routes/dev/starred-names";
import { useCanSend } from "@/stores/dev";
import { type DevGive, useUi } from "@/stores/ui";

/** The most Give gives at once. */
const MAX_COUNT = 99;

/** Gives Link an item, as many as the count says (1 to 99, with a step
 * down and up), and repeats a recent give in one click. */
export function GiveCard() {
  return (
    <DevCard title="Give" icon={Gift}>
      <div className="flex gap-1.5">
        <StarredField label="Item" kind="items" path="dev.give.item" />
        <FieldStar kind="items" path="dev.give.item" />
        <div className="flex h-8 shrink-0 items-center rounded-md border border-control-border bg-surface">
          <CountStep by={-1} />
          <CountInput />
          <CountStep by={1} />
        </div>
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

/** `n` kept within what Give takes. */
const clamp = (n: number) =>
  Math.min(MAX_COUNT, Math.max(1, Math.round(n) || 1));

/** A step button for the count, off once the count is at its limit.
 * Subscribes to whether it is at that limit. */
function CountStep({ by }: { by: 1 | -1 }) {
  const atLimit = useUi((s) =>
    by < 0 ? s.dev.give.count <= 1 : s.dev.give.count >= MAX_COUNT,
  );

  return (
    <GhostIconButton
      aria-label={by < 0 ? "One fewer" : "One more"}
      disabled={atLimit}
      onClick={() =>
        useUi.setPath("dev.give.count", (n: number) => clamp(n + by))
      }
    >
      {by < 0 ? <Minus /> : <Plus />}
    </GhostIconButton>
  );
}

/** The count field. It can be emptied to type a new count, and shows the
 * count again on leaving it. Subscribes to the count. */
function CountInput() {
  const [count, setCount] = useUi.usePath("dev.give.count");

  const [cleared, setCleared] = useState(false);

  return (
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
  );
}

/** Sends the give, once an item is named and the game can be read.
 * Subscribes to whether it can send and whether an item is typed. */
function GiveButton() {
  const typed = useUi((s) => !!s.dev.give.item.trim());

  const can = useCanSend();

  return (
    <Button
      disabled={!can || !typed}
      onClick={() => {
        const { item, count } = useUi.getState().dev.give;
        void give(item.trim(), count);
      }}
    >
      Give
    </Button>
  );
}

/** The last gives, each given again with a click. */
function RecentGives() {
  const gives = useUi((s) => s.dev.recent.gives);

  if (gives.length === 0) return null;

  return (
    <PickRow title="Recent">
      {gives.map((g) => (
        <RecentGive key={giveLabel(g)} g={g} />
      ))}
    </PickRow>
  );
}

/** One recent give, given again with a click. Subscribes to whether it can
 * send. */
function RecentGive({ g }: { g: DevGive }) {
  const can = useCanSend();

  return (
    <Button
      size="sm"
      variant="secondary"
      aria-label={`Give ${giveLabel(g)} again`}
      disabled={!can}
      onClick={() => void give(g.item, g.count)}
    >
      {giveLabel(g)}
    </Button>
  );
}
