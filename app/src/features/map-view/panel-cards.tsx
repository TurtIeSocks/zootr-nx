import type { ComponentProps } from "react";
import { CheckCard } from "@/features/map-view/check-card";
import { MarkCard } from "@/features/map-view/mark-card";
import { usePanel, usePanelStore } from "@/features/map-view/panel-store";
import { RoomCard } from "@/features/map-view/room-card";
import { roomOf } from "@/features/map-view/rooms-data";
import { StoneCard } from "@/features/map-view/stone-card";
import { useAnchor } from "@/features/map-view/use-anchor";
import { useHovered } from "@/features/map-view/use-hovered";
import { useMinimapDrawer } from "@/features/map-view/use-minimap-drawer";
import { useArranging } from "@/features/window-frame";
import { stoneOf } from "@/lib/checks/stones";
import { useChecks } from "@/stores/checks";

/** The map's box, to find the marks in. */
type Box = React.RefObject<HTMLElement | null>;

/** The picked check's or stone's card, and the hovered one's, each beside
 * its mark. On the minimap the card opens in its drawer, beside it: here
 * it would be clipped by the map and cover it. */
export function PanelCards({ box }: { box: Box }) {
  return (
    <>
      <HoveredCards box={box} />
      <MinimapDrawer />
      <PickedCards box={box} />
    </>
  );
}

/** The Checks tab's pick closes. */
const unpick = () => useChecks.setPath("picked", null);

/** The picked mark's card, beside it, once there's a pick, and not on the
 * minimap. It subscribes to the pick and the minimap. */
function PickedCards({ box }: { box: Box }) {
  const picked = useChecks((s) => s.picked);

  const bare = usePanel((s) => s.bare);

  if (bare || !picked) return null;

  return (
    <>
      <CardOfCheck hash={picked} box={box} pinned onClose={unpick} />
      <CardOfStone hash={picked} box={box} onClose={unpick} />
      <CardOfRoom picked={picked} box={box} />
    </>
  );
}

/** The card of the room part a pick names, if it names one, beside its
 * label. */
function CardOfRoom({ picked, box }: { picked: string; box: Box }) {
  const anchor = useAnchor(box, picked);

  const at = roomOf(picked);

  if (!at) return null;

  return <RoomCard at={at} anchor={anchor} onClose={unpick} />;
}

/** The hovered mark's card (a check's, a stone's, or a dev layer's),
 * beside it, while there's a hover, and not on the minimap, which has no cards here. It subscribes to the pick, the
 * hover and the minimap. */
function HoveredCards({ box }: { box: Box }) {
  const bare = usePanel((s) => s.bare);
  const hovered = useHovered(useChecks((s) => s.picked));
  const { unhover, stay, leave } = usePanelStore().getState();

  if (bare || !hovered) return null;

  return (
    <>
      <CardOfCheck
        hash={hovered}
        box={box}
        pinned={false}
        onClose={unhover}
        onEnter={stay}
        onLeave={leave}
      />
      <CardOfStone
        hash={hovered}
        box={box}
        onClose={unhover}
        onEnter={stay}
        onLeave={leave}
      />
      <MarkCard
        hash={hovered}
        box={box}
        onClose={unhover}
        onEnter={stay}
        onLeave={leave}
      />
    </>
  );
}

/** Keeps the minimap's drawer showing the hovered card's check or, with
 * none, the picked one's, on the minimap only. It subscribes to the
 * minimap. */
function MinimapDrawer() {
  const bare = usePanel((s) => s.bare);

  if (!bare) return null;

  return <DrawerFeed />;
}

/** The drawer's feed. It subscribes to the hover, the pick and whether the
 * minimap's being arranged. */
function DrawerFeed() {
  const picked = useChecks((s) => s.picked);

  const store = usePanelStore();
  const hover = usePanel((s) => s.hover);

  // Not while the minimap's being arranged.
  const arranging = useArranging();
  useMinimapDrawer(true, arranging ? null : (hover ?? picked), () => {
    unpick();
    store.getState().unhover();
  });

  return null;
}

/** Props for {@link CardOfCheck}: the card's, with the mark's hash for its
 * row, and the box to find the mark in. */
type CardOfCheckProps = Omit<
  ComponentProps<typeof CheckCard>,
  "row" | "anchor"
> & {
  hash: string;
  box: Box;
};

/** The card of the check marked `hash`, if the map has it, beside its
 * mark. It subscribes to that row, so a change to another row doesn't
 * redraw it. */
function CardOfCheck({ hash, box, ...card }: CardOfCheckProps) {
  const row = usePanel((s) => s.all.find((r) => r.spot.hash === hash));
  const anchor = useAnchor(box, hash);

  return <CheckCard row={row} anchor={anchor} {...card} />;
}

/** Props for {@link CardOfStone}: the card's, with the mark's key for its
 * stone, and the box to find the mark in. */
type CardOfStoneProps = Omit<
  ComponentProps<typeof StoneCard>,
  "stone" | "anchor"
> & {
  hash: string;
  box: Box;
};

/** The card of the gossip stone marked `hash`, if there is one, beside its
 * mark. It subscribes to that stone, so a change to another doesn't redraw
 * it. */
function CardOfStone({ hash, box, ...card }: CardOfStoneProps) {
  const stone = useChecks((s) =>
    s.stones.find((st) => st.name === stoneOf(hash)),
  );

  const anchor = useAnchor(box, hash);

  return <StoneCard stone={stone} anchor={anchor} {...card} />;
}
