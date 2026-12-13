import type { ComponentProps } from "react";
import { CheckCard } from "@/features/map-view/check-card";
import { usePanel } from "@/features/map-view/panel-store";
import { StoneCard } from "@/features/map-view/stone-card";
import { useCard } from "@/features/map-view/use-card";
import { useMinimapDrawer } from "@/features/map-view/use-minimap-drawer";
import { useArranging } from "@/features/window-frame";
import { stoneOf } from "@/lib/checks/stones";
import { useChecks } from "@/stores/checks";

/** The picked check's or stone's card, and the hovered one's, each beside
 * its mark. On the minimap the card opens in its drawer, beside it: here
 * it would be clipped by the map and cover it. */
export function PanelCards({
  box,
}: {
  box: React.RefObject<HTMLElement | null>;
}) {
  // What the marks are drawn from: when it changes, the marks the cards
  // sit beside may have gone, so `useCard` looks for them again.
  usePanel((s) => s.rows);
  usePanel((s) => s.level);
  usePanel((s) => s.hidden);
  const bare = usePanel((s) => s.bare);
  const card = useCard(box);
  // Not while the minimap's being arranged.
  const arranging = useArranging();
  const drawn = card.hovered.hash ?? card.picked.hash;
  useMinimapDrawer(bare, arranging ? null : drawn, () => {
    card.unpick();
    card.unhover();
  });
  if (bare) return null;
  const { picked, hovered } = card;
  return (
    <>
      <CardOfCheck
        hash={picked.hash}
        anchor={picked.anchor}
        pinned
        onClose={card.unpick}
      />
      <CardOfCheck
        hash={hovered.hash}
        anchor={hovered.anchor}
        pinned={false}
        onClose={card.unhover}
        onEnter={card.stay}
        onLeave={card.leave}
      />
      <CardOfStone
        hash={picked.hash}
        anchor={picked.anchor}
        onClose={card.unpick}
      />
      <CardOfStone
        hash={hovered.hash}
        anchor={hovered.anchor}
        onClose={card.unhover}
        onEnter={card.stay}
        onLeave={card.leave}
      />
    </>
  );
}

/** Props for {@link CardOfCheck}: the card's, with the mark's hash for its
 * row. */
type CardOfCheckProps = Omit<ComponentProps<typeof CheckCard>, "row"> & {
  hash: string | null;
};

/** The card of the check marked `hash`, if the map has it. It subscribes to
 * that row, so a change to another row doesn't redraw it. */
function CardOfCheck({ hash, ...card }: CardOfCheckProps) {
  const row = usePanel((s) => s.all.find((r) => r.spot.hash === hash));
  return <CheckCard row={row} {...card} />;
}

/** Props for {@link CardOfStone}: the card's, with the mark's key for its
 * stone. */
type CardOfStoneProps = Omit<ComponentProps<typeof StoneCard>, "stone"> & {
  hash: string | null;
};

/** The card of the gossip stone marked `hash`, if there is one. It
 * subscribes to that stone, so a change to another doesn't redraw it. */
function CardOfStone({ hash, ...card }: CardOfStoneProps) {
  const stone = useChecks((s) =>
    s.stones.find((st) => st.name === stoneOf(hash)),
  );
  return <StoneCard stone={stone} {...card} />;
}
