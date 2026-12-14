import { Pencil } from "lucide-react";
import {
  type ChangeEvent,
  type FocusEvent,
  type KeyboardEvent,
  useEffect,
  useRef,
  useState,
} from "react";
import { Tip } from "@/components/tip";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { useRequestState } from "@/lib/request";
import { cn } from "@/lib/utils";

/** Props for {@link InlineEdit}. */
interface InlineEditProps {
  value: string;
  /** What the text is, for its field and its hint: "Name". */
  label: string;
  /** Saves the trimmed text, throwing why it couldn't. A failure is a
   * toast. */
  onSave: (text: string) => Promise<unknown>;
  /** Refuses a blank text: the old one stays. */
  required?: boolean;
  /** Lets the text run over lines: Enter saves, Shift+Enter breaks. */
  multiline?: boolean;
  /** What a blank text says, on hover, as the way to add one. */
  empty?: string;
  /** The element the text sits in, so a title stays a heading. */
  as?: "h2" | "p";
  /** Styles the text. */
  className?: string;
}

/** Text that turns into a field on a click: Enter or leaving it saves, Esc
 * cancels. Hovering or focusing the text shows a pencil. */
export function InlineEdit({
  value,
  label,
  onSave,
  required = false,
  multiline = false,
  empty,
  as: As = "p",
  className,
}: InlineEditProps) {
  const { busy, run } = useRequestState();
  const settled = useRef(false);
  const back = useRef<HTMLButtonElement>(null);
  const refocus = useRef(false);

  const [editing, setEditing] = useState(false);
  const [text, setText] = useState(value);

  const begin = () => {
    settled.current = false;
    setText(value);
    setEditing(true);
  };
  const finish = (save: boolean, byKey = false) => {
    if (settled.current) return;
    settled.current = true;
    refocus.current = byKey;
    setEditing(false);
    const next = text.trim();
    if (!save || next === value.trim() || (required && !next)) return;
    void run(() => onSave(next));
  };
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      finish(false, true);
    } else if (e.key === "Enter" && !(multiline && e.shiftKey)) {
      e.preventDefault();
      finish(true, true);
    }
  };

  // A key that ends the edit hands focus back to the text, so the keyboard
  // doesn't lose its place.
  useEffect(() => {
    if (!editing && refocus.current) {
      refocus.current = false;
      back.current?.focus();
    }
  }, [editing]);

  if (editing) {
    const props = {
      autoFocus: true,
      "aria-label": label,
      value: text,
      onChange: (e: ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) =>
        setText(e.target.value),
      onKeyDown,
      onBlur: () => finish(true),
      onFocus: (e: FocusEvent<HTMLInputElement | HTMLTextAreaElement>) =>
        e.target.select(),
    };
    return multiline ? (
      <Textarea {...props} rows={2} className="min-h-0" />
    ) : (
      <Input {...props} clearable={false} className="h-9 text-base" />
    );
  }

  const shown = busy ? text.trim() || value : value;

  return (
    <As className={cn("min-w-0", className)}>
      <Tip tip={value ? `Edit ${label}` : ""}>
        <button
          ref={back}
          type="button"
          onClick={begin}
          className="group/edit inline-flex max-w-full cursor-text items-center gap-2 rounded-sm text-left outline-none focus-visible:shadow-[0_0_0_1px_var(--focus)]"
        >
          {shown ? (
            <span
              className={cn(
                "min-w-0",
                multiline ? "whitespace-pre-line" : "truncate",
              )}
            >
              {shown}
            </span>
          ) : (
            <span className="text-ink-faint opacity-0 transition-opacity duration-(--duration-fast) group-hover/edit:opacity-100 group-focus-visible/edit:opacity-100">
              {empty}
            </span>
          )}
          <Pencil
            aria-hidden
            className="size-3.5 shrink-0 text-ink-faint opacity-0 transition-opacity duration-(--duration-fast) group-hover/edit:opacity-100 group-focus-visible/edit:opacity-100"
          />
        </button>
      </Tip>
    </As>
  );
}
