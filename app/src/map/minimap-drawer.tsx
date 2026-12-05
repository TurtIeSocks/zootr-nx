import { useEffect, useState } from "react";
import { commands, type DrawerCard, events } from "@/bindings";
import { stoneOf } from "@/checks/stones";
import { cn } from "@/lib/utils";
import { CheckCard } from "@/map/check-card";
import { FlatCards } from "@/map/flat-cards";
import { StoneCard } from "@/map/stone-card";
import { SLIDE, WIDTH } from "@/map/use-minimap-drawer";
import { listening } from "@/pop-out/overlay";
import { init as initChecks, useChecks } from "@/stores/checks";
import { init as initSeeds } from "@/stores/seeds";

/** The drawer's window: the card of the check picked on the minimap,
 * sliding out from under the minimap's edge and back in before it hides.
 * The card closes as the minimap's own would. */
export function DrawerWindow() {
  const [card, setCard] = useState<DrawerCard | null>(null);
  // The last card stays drawn while it slides away.
  const [last, setLast] = useState<string | null>(null);
  const [rows] = useChecks.usePath("rows");
  const [stones] = useChecks.usePath("stones");

  useEffect(() => {
    void initSeeds();
    void initChecks();
    document.documentElement.style.backgroundColor = "transparent";
    document.body.style.backgroundColor = "transparent";
    void commands.drawerCard().then(setCard);
    return listening((cb) => events.drawerCard.listen(cb), setCard);
  }, []);

  const open = !!card?.hash;
  useEffect(() => {
    if (card?.hash) setLast(card.hash);
  }, [card?.hash]);
  // Hidden once it's slid shut, since the page can't be seen through.
  useEffect(() => {
    if (open) return;
    const hide = window.setTimeout(() => void commands.drawerShut(), SLIDE);
    return () => window.clearTimeout(hide);
  }, [open]);

  const close = () => void commands.minimapDrawer(null, WIDTH);
  const stone = stones.find((s) => s.name === stoneOf(last));
  const row = rows.find((r) => r.spot.hash === last);
  // Left of the minimap (start) it slides out leftward, from its right.
  const left = card?.side !== "end";
  return (
    <div className="flex h-full overflow-hidden p-2">
      <div
        data-open={open}
        className={cn(
          "flex max-h-full w-full transition-transform ease-out",
          left ? "justify-end" : "justify-start",
          left ? "translate-x-full" : "-translate-x-full",
          open && "translate-x-0",
        )}
        style={{ transitionDuration: `${SLIDE}ms` }}
      >
        <FlatCards value>
          {stone ? (
            <StoneCard stone={stone} anchor={null} onClose={close} />
          ) : (
            <CheckCard row={row} anchor={null} pinned onClose={close} />
          )}
        </FlatCards>
      </div>
    </div>
  );
}
