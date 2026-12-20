import { commands, type RuleWord } from "@/bindings";
import { kept, useVersion } from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";
import { useLoad } from "@/lib/use-load";

/** No place's words. */
const NONE: RuleWord[] = [];

/** A place's words by `place@version`. */
const loadWords = kept(async (place) =>
  place ? call(commands.devRuleWords(place)) : NONE,
);

/** What a rule typed in `place` may say, read again for each version of
 * the logic, none until read. */
export function useRuleWords(place: string): RuleWord[] {
  const version = useVersion();

  const words = useLoad(loadWords, `${place}@${version}`, true);

  return words.status === "ok" ? words.data : NONE;
}

/** What a word of a rule is made of: `item:bow`, `switch:room-b`. */
const WORD = /[\w:#.-]/;

/** The word around `caret` in `text`: where it starts and ends. */
export function wordAt(text: string, caret: number) {
  let start = caret;
  let end = caret;
  while (start > 0 && WORD.test(text[start - 1] ?? "")) start--;
  while (end < text.length && WORD.test(text[end] ?? "")) end++;
  return { start, end, word: text.slice(start, end) };
}

/** `text` with the word around `caret` replaced by `word`, and where the
 * caret goes after it. */
export function takeWord(text: string, caret: number, word: string) {
  const { start, end } = wordAt(text, caret);
  return {
    text: text.slice(0, start) + word + text.slice(end),
    caret: start + word.length,
  };
}

/** How many words the list offers at once. */
const SHOWN = 8;

/** The words that complete `typed`: those it starts first, then those
 * holding it. None for nothing typed, or a word already whole. */
export function matching(words: RuleWord[], typed: string) {
  if (!typed) return NONE;
  const low = typed.toLowerCase();
  const starts = words.filter((w) => w.word.toLowerCase().startsWith(low));
  const holds = words.filter(
    (w) =>
      !w.word.toLowerCase().startsWith(low) &&
      w.word.toLowerCase().includes(low),
  );
  const all = [...starts, ...holds].slice(0, SHOWN);
  return all.length === 1 && all[0]?.word === typed ? NONE : all;
}
