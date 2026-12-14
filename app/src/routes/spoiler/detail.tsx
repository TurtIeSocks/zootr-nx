import { Needs } from "@/components/needs";
import { Tip } from "@/components/tip";
import { itemOf, ruleInWords, whereOf } from "@/lib/spoiler/rows";
import { GivenAtStart } from "@/routes/spoiler/given-at-start";
import { HeroStar } from "@/routes/spoiler/hero-star";
import { PickButton } from "@/routes/spoiler/pick-button";
import { useSpoiler } from "@/routes/spoiler/spoiler-context";

/** The picked check and its rule, each item it names linked to the round
 * and check that gives it. Nothing while no check is picked. */
export function Detail() {
  const { spoiler, picked } = useSpoiler();

  const spot = spoiler.spots.find((s) => s.hash === picked);

  if (!spot) return null;

  const parts = ruleInWords(spot, spoiler.spots, spoiler.start.items);

  return (
    <section
      aria-label="Check detail"
      className="border-line border-t bg-surface px-5 py-3 text-[13px]"
    >
      <p className="flex items-center gap-1.5 font-medium">
        {whereOf(spot)} → {itemOf(spot)}
        {spot.given && <GivenAtStart />}
        {spot.hero && <HeroStar />}
      </p>
      <Needs
        label="Needs"
        parts={parts}
        empty="no rule, logic has no location here"
        giver={(p) => (
          <Tip tip={whereOf(p.giver)}>
            <PickButton
              hash={p.giver.hash}
              className="font-medium text-ink underline decoration-line-strong underline-offset-2 hover:decoration-ink"
            >
              {p.name}
              {p.giver.round != null && ` (round ${p.giver.round})`}
            </PickButton>
          </Tip>
        )}
      />
    </section>
  );
}
