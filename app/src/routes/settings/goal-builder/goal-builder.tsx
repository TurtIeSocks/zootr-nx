import { Plus } from "lucide-react";
import { useMemo } from "react";
import type { SettingDef } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { InlineError } from "@/components/callout";
import { Spinner } from "@/components/load-gate";
import { goalOf } from "@/lib/settings";
import { useLoad } from "@/lib/use-load";
import { useDraft } from "@/stores/draft";
import { EMPTY, loadCards, openCard } from "./cards";
import { GoalCard } from "./goal-card";
import { GoalDialog } from "./goal-dialog";
import { TooMany } from "./too-many";

/** Props for {@link GoalBuilder}. */
interface GoalBuilderProps {
  def: SettingDef;
  disabled: boolean;
}

/** A goal setting as cards: each an "and" of what it picks, the cards
 * joined by "or", and a button to add one. Subscribes to the draft's
 * settings, which say what a card leaves out. */
export function GoalBuilder({ def, disabled }: GoalBuilderProps) {
  const text = useDraft((s) => goalOf(def, s.config.settings)) ?? "";
  const settings = useDraft((s) => s.config.settings);

  const key = useMemo(() => ({ text, settings }), [text, settings]);

  const cards = useLoad(loadCards, key, true);

  if (cards.status === "error") return <InlineError error={cards.error} />;

  if (cards.status === "loading") return <Spinner />;

  return (
    <div className="flex w-96 flex-col gap-1.5">
      {cards.data.kind === "ReadOnly" ? (
        <TooMany
          def={def}
          reads={cards.data.reads}
          why={cards.data.why}
          disabled={disabled}
        />
      ) : (
        cards.data.cards.map((shown, at) => (
          // A card is its place in the goal: its text can repeat.
          // biome-ignore lint/suspicious/noArrayIndexKey: see above
          <div key={at} className="flex flex-col gap-1.5">
            {at > 0 && (
              <span className="self-center text-ink-muted text-xs">or</span>
            )}
            <GoalCard def={def} shown={shown} at={at} disabled={disabled} />
          </div>
        ))
      )}
      {cards.data.kind === "Cards" && (
        <GhostButton
          className="self-start"
          disabled={disabled}
          onClick={() => openCard(def, { at: "new", card: EMPTY })}
        >
          <Plus />
          Add a goal
        </GhostButton>
      )}
      <GoalDialog def={def} />
    </div>
  );
}
