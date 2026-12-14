import { useEffect, useRef, useState } from "react";
import { commands, type DrawerCard, events } from "@/bindings";
import {
  CheckCard,
  FlatCards,
  SLIDE,
  StoneCard,
  WIDTH,
} from "@/features/map-view";
import { listening } from "@/features/window-frame";
import { stoneOf } from "@/lib/checks/stones";
import { cn } from "@/lib/utils";
import { init as initChecks, useChecks } from "@/stores/checks";
import { init as initSeeds } from "@/stores/seeds";

/** The drawer's margin round its card (`p-2`), in logical pixels. */
const PAD = 8;

/** The drawer's window: the card of the check picked on the minimap,
 * sliding out from under the minimap's edge and back in before it hides.
 * The card closes as the minimap's own would. */
export function DrawerWindow() {
  const [card, setCard] = useState<DrawerCard | null>(null);
  // The last card stays drawn while it slides away.
  const [last, setLast] = useState<string | null>(null);

  const stones = useChecks((s) => s.stones);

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

  // The window fits the card, which the app keeps to the minimap's height.
  const measured = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const box = measured.current;
    if (!box || typeof ResizeObserver === "undefined") return;
    let told = 0;
    const fit = new ResizeObserver(() => {
      const height = Math.ceil(box.getBoundingClientRect().height);
      if (height !== told) void commands.drawerFit(height);
      told = height;
    });
    fit.observe(box);
    return () => fit.disconnect();
  }, []);

  const close = () => void commands.minimapDrawer(null, WIDTH);
  const stone = stones.find((s) => s.name === stoneOf(last));
  // Left of the minimap (start) it slides out leftward, from its right.
  const left = card?.side !== "end";
  // Level with the minimap's bottom (end), or its top.
  const low = card?.align !== "start";
  const room = card?.room ? `${card.room - 2 * PAD}px` : "100%";

  return (
    <div
      className={cn(
        "flex h-full flex-col overflow-hidden",
        low ? "justify-end" : "justify-start",
      )}
    >
      <div
        ref={measured}
        data-open={open}
        className={cn(
          "flex w-full shrink-0 p-2 transition-transform ease-out",
          left ? "justify-end" : "justify-start",
          left ? "translate-x-full" : "-translate-x-full",
          open && "translate-x-0",
        )}
        style={
          {
            transitionDuration: `${SLIDE}ms`,
            "--room": room,
          } as React.CSSProperties
        }
      >
        <FlatCards value>
          {stone ? (
            <StoneCard stone={stone} anchor={null} onClose={close} />
          ) : (
            <LastCheckCard hash={last} onClose={close} />
          )}
        </FlatCards>
      </div>
    </div>
  );
}

/** The card of the check last picked. Subscribes to the rows, so a change
 * of them draws this alone and not the drawer's frame. */
function LastCheckCard({
  hash,
  onClose,
}: {
  hash: string | null;
  onClose: () => void;
}) {
  const row = useChecks((s) => s.rows.find((r) => r.spot.hash === hash));

  return <CheckCard row={row} anchor={null} pinned onClose={onClose} />;
}
