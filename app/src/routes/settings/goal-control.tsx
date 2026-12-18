import { useEffect, useState } from "react";
import type { SettingDef } from "@/bindings";
import { Input } from "@/components/ui/input";
import { controlId, labelId } from "@/lib/setting";
import { goalOf } from "@/lib/settings";
import { useDraft } from "@/stores/draft";

/** Props for {@link GoalControl}. */
interface GoalControlProps {
  def: SettingDef;
  disabled: boolean;
  onCommit: (value: string) => void;
}

/** A goal setting's text box, saved once it's left or Enter pressed. */
export function GoalControl({ def, disabled, onCommit }: GoalControlProps) {
  const value = useDraft((s) => goalOf(def, s.config.settings)) ?? "";

  const [typed, setTyped] = useState(value);

  useEffect(() => {
    setTyped(value);
  }, [value]);

  return (
    <Input
      id={controlId(def)}
      aria-labelledby={labelId(def)}
      boxClassName="w-56"
      spellCheck={false}
      value={typed}
      disabled={disabled}
      onChange={(e) => setTyped(e.target.value)}
      onBlur={() => {
        if (typed !== value) onCommit(typed);
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") e.currentTarget.blur();
      }}
    />
  );
}
