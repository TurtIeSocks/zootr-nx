import { type KeyboardEvent, useRef, useState } from "react";
import { Input } from "@/components/ui/input";
import {
  Popover,
  PopoverAnchor,
  PopoverContent,
} from "@/components/ui/popover";
import {
  matching,
  takeWord,
  useRuleWords,
  wordAt,
} from "@/features/map-view/room-card/rule-words";
import { cn } from "@/lib/utils";

/** Props for {@link RuleBox}. */
interface RuleBoxProps {
  /** The place the rule is read in, whose words it offers. */
  place: string;
  value: string;
  onChange: (value: string) => void;
  label: string;
  /** In grey while it's empty: a check's kind's need. */
  placeholder?: string;
}

/** A rule to type (hand-owned places spec, C2): the words it may say,
 * filtered by the word under the caret, Tab or Enter to take one. Red
 * while the form around it (`group/rule`) says it doesn't read. */
export function RuleBox({
  place,
  value,
  onChange,
  label,
  placeholder,
}: RuleBoxProps) {
  const words = useRuleWords(place);

  const input = useRef<HTMLInputElement>(null);

  const [caret, setCaret] = useState<number | null>(null);
  const [active, setActive] = useState(0);

  const shown =
    caret === null ? [] : matching(words, wordAt(value, caret).word);
  const lit = Math.min(active, shown.length - 1);

  const take = (word: string) => {
    if (caret === null) return;
    const next = takeWord(value, caret, word);
    onChange(next.text);
    setCaret(next.caret);
    setActive(0);
    requestAnimationFrame(() =>
      input.current?.setSelectionRange(next.caret, next.caret),
    );
  };
  const onKey = (e: KeyboardEvent<HTMLInputElement>) => {
    const pick = shown[lit];
    if (e.key === "Escape" && shown.length) {
      e.preventDefault();
      setCaret(null);
    } else if (e.key === "ArrowDown" && shown.length) {
      e.preventDefault();
      setActive((lit + 1) % shown.length);
    } else if (e.key === "ArrowUp" && shown.length) {
      e.preventDefault();
      setActive((lit - 1 + shown.length) % shown.length);
    } else if ((e.key === "Tab" || e.key === "Enter") && pick) {
      e.preventDefault();
      take(pick.word);
    }
  };

  return (
    <Popover open={shown.length > 0}>
      <PopoverAnchor asChild>
        <div className="flex-1">
          <Input
            ref={input}
            aria-label={label}
            placeholder={placeholder}
            value={value}
            onChange={(e) => {
              onChange(e.target.value);
              setCaret(e.target.selectionStart);
              setActive(0);
            }}
            onKeyDown={onKey}
            onBlur={() => setCaret(null)}
            className="h-7 font-mono text-xs group-data-[refused]/rule:border-danger group-data-[refused]/rule:ring-1 group-data-[refused]/rule:ring-danger"
            clearable={false}
          />
        </div>
      </PopoverAnchor>
      <PopoverContent
        align="start"
        sideOffset={4}
        className="w-72 p-1"
        onOpenAutoFocus={(e) => e.preventDefault()}
        onCloseAutoFocus={(e) => e.preventDefault()}
      >
        <ul aria-label={`Words for ${label}`}>
          {shown.map((w, i) => (
            <li key={w.word}>
              <button
                type="button"
                className={cn(
                  "w-full rounded px-1.5 py-0.5 text-left text-xs",
                  i === lit && "bg-surface-sunken",
                )}
                onMouseDown={(e) => {
                  e.preventDefault();
                  take(w.word);
                }}
              >
                <span className="font-mono">{w.word}</span>
                {w.doc && (
                  <span className="ml-1.5 text-ink-faint">{w.doc}</span>
                )}
              </button>
            </li>
          ))}
        </ul>
      </PopoverContent>
    </Popover>
  );
}
