import type { KeyboardEvent } from "react";
import { useState } from "react";
import type { Change } from "@/bindings";
import { RequestError } from "@/components/request-error";
import { Input } from "@/components/ui/input";
import { useRequestError, useRun } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { label } from "@/stores/live";

/** Props for {@link LabelInput}. */
interface LabelInputProps {
  /** The value it labels. */
  change: Change;
  /** Closes the editor. */
  onDone: () => void;
}

/** An inline label editor. Enter saves, Esc cancels, empty removes. */
export function LabelInput({ change, onDone }: LabelInputProps) {
  return (
    <RequestProvider inline>
      <div>
        <LabelField change={change} onDone={onDone} />
        <RequestError className="mt-0.5 font-sans" />
      </div>
    </RequestProvider>
  );
}

/** The editor's text box. Leaving it closes the editor, unless saving
 * failed and its error is showing. */
function LabelField({ change, onDone }: LabelInputProps) {
  const error = useRequestError();
  const run = useRun();

  const [text, setText] = useState(change.label ?? "");

  const key = (e: KeyboardEvent) => {
    if (e.key === "Escape") onDone();
    if (e.key !== "Enter") return;
    run(async () => {
      await label(change.hash, text);
      onDone();
    });
  };

  return (
    <Input
      autoFocus
      aria-label="Label"
      className="h-6 px-1.5 font-mono text-xs"
      value={text}
      onChange={(e) => setText(e.target.value)}
      onKeyDown={key}
      onBlur={error ? undefined : onDone}
    />
  );
}
