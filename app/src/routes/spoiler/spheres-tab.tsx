import { type ReactNode, useMemo } from "react";
import type { Held, Spot } from "@/bindings";
import {
  type Card,
  columns,
  itemOf,
  needed,
  unlocks,
  whereOf,
} from "@/lib/spoiler/rows";
import { cn } from "@/lib/utils";
import { type Glow, GlowContext, useGlow } from "@/routes/spoiler/glow";
import { HeroStar } from "@/routes/spoiler/hero-star";
import { ItemIcon } from "@/routes/spoiler/item-icon";
import { PickButton } from "@/routes/spoiler/pick-button";
import { useSpoiler } from "@/routes/spoiler/spoiler-context";
import { useUi } from "@/stores/ui";

/** A column a round, a card a check or source it collects. The cards
 * related to the pick glow. */
export function SpheresTab() {
  const { spoiler } = useSpoiler();

  const heroOnly = useUi((s) => s.spoiler.heroOnly);

  const glows = useGlows();

  return (
    <GlowContext value={glows}>
      <div className="flex min-h-full gap-3 px-5 py-4">
        <StartColumn />
        {columns(spoiler, heroOnly).map((col) => {
          const name = `Round ${col.round}`;
          return (
            <section key={col.round} className="w-52 shrink-0">
              <h3 className="mb-2 font-semibold text-[13px]">{name}</h3>
              <ul aria-label={name} className="flex flex-col gap-2">
                {col.cards.map((c) => (
                  <li key={c.kind === "check" ? c.spot.hash : c.name}>
                    <CardView card={c} />
                  </li>
                ))}
              </ul>
            </section>
          );
        })}
      </div>
    </GlowContext>
  );
}

/** What logic counts Link as having before round 1: his items, then the
 * settings its rules read. Seeds from before it was kept show none. */
function StartColumn() {
  const { start } = useSpoiler().spoiler;

  if (start.items.length === 0 && start.settings.length === 0) return null;

  return (
    <section className="w-52 shrink-0">
      <h3 className="mb-2 font-semibold text-[13px]">Start</h3>
      <ul aria-label="Start" className="flex flex-col gap-2">
        {start.items.map((h) => (
          <StartCard key={h.item} held={h} />
        ))}
        {start.settings.map((s) => (
          <li
            key={s}
            className={cn(CARD, "border-line border-dashed text-ink-muted")}
          >
            {s}
          </li>
        ))}
      </ul>
    </section>
  );
}

/** Props for {@link CardView}. */
interface CardViewProps {
  card: Card;
}

/** A source as a dashed note, or a check as a card that picks it. */
function CardView({ card }: CardViewProps) {
  const glow = useGlow(card.kind === "check" ? card.spot.hash : undefined);

  if (card.kind === "source")
    return (
      <div className={cn(CARD, "border-line border-dashed text-ink-muted")}>
        {card.name}
      </div>
    );

  const s = card.spot;

  return (
    <PickButton
      hash={s.hash}
      data-glow={glow}
      className={cn(
        CARD,
        "border-line bg-surface hover:bg-surface-hover data-picked:border-primary data-picked:bg-primary-soft",
      )}
    >
      <span className="flex items-center gap-1.5 font-medium">
        <ItemIcon item={s.item} />
        <span className="min-w-0 flex-1">
          {itemOf(s)}
          <GlowNote glow={glow} />
        </span>
        {s.hero && <HeroStar />}
      </span>
      <Where spot={s} />
    </PickButton>
  );
}

/** Props for {@link StartCard}. */
interface StartCardProps {
  held: Held;
}

/** An item Link starts with, then where each copy came from: the checks
 * whose pool slots it left, and the preset or starting inventory that
 * gave the rest. Seeds from before they were kept show neither. */
function StartCard({ held: h }: StartCardProps) {
  const { spoiler } = useSpoiler();
  const glow = useGlow(h.item);

  const from = (h.from ?? []).flatMap(
    (hash) => spoiler.spots.find((s) => s.hash === hash) ?? [],
  );

  return (
    <li data-glow={glow} className={cn(CARD, "border-line")}>
      <span className="flex items-center gap-1.5">
        <ItemIcon item={h.item} />
        <span className="min-w-0 flex-1">
          {h.name}
          <GlowNote glow={glow} />
        </span>
        {h.count > 1 && <span className="text-ink-muted">×{h.count}</span>}
      </span>
      {from.map((s) => (
        <Where key={s.hash} spot={s} />
      ))}
      {h.via && <Origin>{h.via}</Origin>}
    </li>
  );
}

/** Says how a card relates to the pick, to screen readers only. */
function GlowNote({ glow }: { glow?: Glow }) {
  return glow && <span className="sr-only"> ({NOTES[glow]})</span>;
}

/** A card's second line: where it is, or where it came from. */
function Origin({ children }: { children: ReactNode }) {
  return <span className="mt-1 block text-ink-muted">{children}</span>;
}

/** Where a check is, as a card's second line. */
function Where({ spot }: { spot: Spot }) {
  return <Origin>{whereOf(spot)}</Origin>;
}

/** What screen readers hear after a glowing card's name. */
const NOTES: Record<Glow, string> = {
  all: "needed",
  any: "one option",
  unlocked: "unlocked",
};

/** What every card in a column shares. What the pick needs glows gold,
 * dashed when it's one option, and what it unlocks glows blue. */
const CARD =
  "w-full rounded-md border px-2.5 py-2 text-left text-[12.5px] transition-[background-color,border-color,box-shadow] duration-(--duration-fast) data-[glow=all]:border-gold data-[glow=all]:bg-gold-soft data-[glow=all]:ring-3 data-[glow=all]:ring-gold/35 data-[glow=any]:border-gold data-[glow=any]:border-dashed data-[glow=any]:bg-gold-soft data-[glow=unlocked]:border-info-ink data-[glow=unlocked]:bg-info-soft";

/** How each card relates to the picked one, by key. A card the pick both
 * needs and unlocks shows as needed. */
function useGlows(): Map<string, Glow> {
  const { spoiler, picked } = useSpoiler();

  return useMemo(() => {
    const { spots, start } = spoiler;
    const spot = spots.find((s) => s.hash === picked);
    if (!spot) return new Map();
    const glows = new Map<string, Glow>(
      [...unlocks(spot, spots, start.items)].map((h) => [h, "unlocked"]),
    );
    for (const [key, need] of needed(spot, spots, start.items))
      glows.set(key, need);
    return glows;
  }, [spoiler, picked]);
}
