import { useEffect, useState } from "react";
import { commands } from "@/bindings";
import { call } from "@/lib/api";

/** How long typing rests before the rule is read, in ms. */
const REST = 250;

/** Why `text` doesn't read as a rule in `place`, once typing rests: null
 * while it reads, or holds nothing. */
export function useRuleCheck(place: string, text: string) {
  const [refused, setRefused] = useState<string | null>(null);

  useEffect(() => {
    const rule = text.trim();
    if (!rule) {
      setRefused(null);
      return;
    }
    let live = true;
    const timer = window.setTimeout(() => {
      call(commands.devRuleCheck(place, rule)).then(
        (why) => live && setRefused(why),
        () => live && setRefused(null),
      );
    }, REST);
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [place, text]);

  return refused;
}
