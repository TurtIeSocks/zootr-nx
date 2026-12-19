import {
  commands,
  type GoalCard,
  type GoalCards,
  type SettingDef,
} from "@/bindings";
import { call } from "@/lib/api";
import type { Settings } from "@/lib/config";
import { goalOf } from "@/lib/settings";
import { changeDraft, draftNow } from "@/stores/draft";
import type { GoalEdit } from "@/stores/moments-settings";
import { useShell } from "@/stores/shell";

/** What the list loads: the setting's text, and the settings that say what
 * a card leaves out. */
export interface CardsKey {
  text: string;
  settings: Settings;
}

export const loadCards = ({ text, settings }: CardsKey) =>
  call(commands.goalCards(text, settings));

/** A card with nothing picked, for a new goal. */
export const EMPTY: GoalCard = { items: {}, bosses: [], groups: {}, hearts: 0 };

/** Whether `card` asks for anything. */
export const asksNothing = (card: GoalCard) =>
  Object.keys(card.items).length === 0 &&
  card.bosses.length === 0 &&
  card.hearts === 0 &&
  Object.values(card.groups).every((n) => !n);

/** Opens `def`'s dialog on `edit`, or closes it. */
export const openCard = (def: SettingDef, edit: GoalEdit | undefined) =>
  useShell.setPath(`settings.goal.${def.id}.edit`, edit);

/** The setting's cards as they stand now, read at the moment of a change. */
async function cardsNow(def: SettingDef): Promise<GoalCard[]> {
  const settings = draftNow().settings;
  const now: GoalCards = await loadCards({
    text: goalOf(def, settings) ?? "",
    settings,
  });
  return now.kind === "Cards" ? now.cards.map((c) => c.card) : [];
}

/** Writes `cards` as `def`'s text. */
async function write(def: SettingDef, cards: GoalCard[]) {
  const text = await call(commands.goalText(cards));
  await changeDraft({ [def.id]: text });
}

/** Saves the open card where `edit` says, and closes the dialog. */
export async function saveCard(def: SettingDef, edit: GoalEdit) {
  const cards = edit.at === "rebuild" ? [] : await cardsNow(def);
  if (typeof edit.at === "number") cards[edit.at] = edit.card;
  else cards.push(edit.card);
  await write(def, cards);
  openCard(def, undefined);
}

/** Removes card `at` from `def`'s goal. */
export async function removeCard(def: SettingDef, at: number) {
  const cards = await cardsNow(def);
  await write(
    def,
    cards.filter((_, i) => i !== at),
  );
}
