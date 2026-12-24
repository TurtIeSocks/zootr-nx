import { useState } from "react";
import { Input } from "@/components/ui/input";
import { RuleBox } from "@/features/map-view/room-card/rule-box";
import { useRefill } from "@/features/map-view/room-card/use-refill";
import { useRuleCheck } from "@/features/map-view/room-card/use-rule-check";
import { useWrite } from "@/features/map-view/room-card/use-write";
import { SubmitButton } from "@/features/map-view/submit-button";

/** Props for {@link RuleForm}. */
interface RuleFormProps {
  place: string;
  /** The rule as it stands, switches by name. */
  needs: string;
  /** Its note as it stands, or none where the entry keeps no note. */
  why?: string;
  label: string;
  /** In grey under an empty rule: a check's kind's need. */
  placeholder?: string;
  /** An empty rule saves: a check's goes back to its kind's. */
  empty?: boolean;
  /** A new entry: it saves as it stands. */
  fresh?: boolean;
  /** A rule saves only with its note, as a check's own does. */
  noted?: boolean;
  /** Writes the rule and the note, both trimmed. */
  save: (needs: string, why: string) => Promise<unknown>;
}

/** A rule and its note to edit and save. Save is off until one says
 * something new, and while the rule doesn't read. */
export function RuleForm({
  place,
  needs,
  why,
  label,
  placeholder,
  empty = false,
  fresh = false,
  noted = false,
  save,
}: RuleFormProps) {
  const write = useWrite();

  const [rule, setRule] = useState(needs);

  const ruleSaved = useRefill(needs, rule, setRule);
  const refused = useRuleCheck(place, rule);

  const [note, setNote] = useState(why ?? "");

  const noteSaved = useRefill(why ?? "", note, setNote);

  const next = rule.trim();
  const said = note.trim();
  const same = !fresh && next === needs && said === (why ?? "");
  const bare = noted && Boolean(next) && !said;

  return (
    <form
      className="group/rule mt-1"
      data-refused={refused ? "" : undefined}
      onSubmit={(e) => {
        e.preventDefault();
        if (refused) return;
        write(async () => {
          await save(next, said);
          ruleSaved();
          noteSaved();
        });
      }}
    >
      <div className="flex items-center gap-1">
        <RuleBox
          place={place}
          value={rule}
          onChange={setRule}
          label={label}
          placeholder={placeholder}
        />
        <SubmitButton
          off={same || bare || Boolean(refused) || (!next && !empty)}
        >
          Save
        </SubmitButton>
      </div>
      {refused && (
        <p role="alert" className="mt-0.5 text-[11px] text-danger-ink">
          {refused}
        </p>
      )}
      {why !== undefined && (
        <Input
          aria-label={`Why: ${label}`}
          placeholder={
            noted
              ? "Why, which a rule of its own needs"
              : "Why: a guide's line, a play"
          }
          value={note}
          onChange={(e) => setNote(e.target.value)}
          className="mt-1 h-6 text-[11px]"
          clearable={false}
        />
      )}
    </form>
  );
}
