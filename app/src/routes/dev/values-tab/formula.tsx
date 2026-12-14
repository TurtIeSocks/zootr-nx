import { Sigma } from "lucide-react";
import { linkClass } from "@/components/styles";
import { DevCard } from "@/routes/dev/shared/cards";
import { load } from "@/routes/dev/values-tab/use-value";
import { useDev } from "@/stores/dev";

/** A BoolExp's formula. The game keeps no value for it, so each name in
 * it loads that name, to set instead. */
export function Formula({ expr }: { expr: string }) {
  // Each part keyed by where it starts in the formula.
  let at = 0;
  const parts = expr.split(/([\w.]+)/).map((text) => {
    const part = { text, at };
    at += text.length;
    return part;
  });

  return (
    <DevCard
      title="Worked Out, Not Stored"
      icon={Sigma}
      meta="set the values in it"
    >
      <p className="text-ink-muted text-xs">
        Worked out from the values in it, so set those instead
      </p>
      <p className="type-mono mt-2 break-words rounded-md bg-surface-sunken px-2.5 py-2 text-xs">
        {parts.map(({ text, at }) => (
          <FormulaPart key={at} text={text} />
        ))}
      </p>
    </DevCard>
  );
}

/** One part of the formula: a button that loads it when it is a known
 * name, else plain text. Subscribes to whether it is a known name. */
function FormulaPart({ text }: { text: string }) {
  const known = useDev((s) => s.options.names.includes(text));

  return known ? (
    <button type="button" className={linkClass} onClick={() => load(text)}>
      {text}
    </button>
  ) : (
    <span>{text}</span>
  );
}
