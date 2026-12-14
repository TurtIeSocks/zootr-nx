import { Flag } from "lucide-react";
import { type FormEvent, useEffect, useState } from "react";
import { GhostButton } from "@/components/buttons/ghost";
import { typing } from "@/components/log-view/keys";
import { RequestError } from "@/components/request-error";
import { Tip } from "@/components/tip";
import { Input } from "@/components/ui/input";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { mark, useLive } from "@/stores/live";

/** Marks the log with what happened, from a popover that M also opens.
 * Only while recording, since the session writes it. */
export function MarkButton() {
  const state = useLive((s) => s.status.state);

  const [open, setOpen] = useState(false);

  const on = state === "Recording";

  useEffect(() => {
    // A popover left open when recording stops stays shut on the next one.
    if (!on) {
      setOpen(false);
      return;
    }
    const key = (e: KeyboardEvent) => {
      if (e.key !== "m" || e.metaKey || e.ctrlKey || e.altKey || typing(e))
        return;
      e.preventDefault();
      setOpen(true);
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [on]);

  return (
    <Popover open={open && on} onOpenChange={setOpen}>
      <Tip
        wrap
        tip={
          on
            ? "Drops a note in the log at this moment (M)"
            : "Marks need a recording"
        }
      >
        <PopoverTrigger asChild>
          <GhostButton disabled={!on}>
            <Flag />
            Mark
          </GhostButton>
        </PopoverTrigger>
      </Tip>
      <PopoverContent align="end" className="w-72 p-2">
        <RequestProvider inline>
          <MarkForm onDone={() => setOpen(false)} />
        </RequestProvider>
      </PopoverContent>
    </Popover>
  );
}

/** Props for {@link MarkForm}. */
interface MarkFormProps {
  onDone: () => void;
}

/** The marker's text. Enter adds it; blank marks it "Mark". It mounts with
 * the popover, so each opening starts empty. */
function MarkForm({ onDone }: MarkFormProps) {
  const [what, setWhat] = useState("");

  const { run } = useRequest();

  const submit = (e: FormEvent) => {
    e.preventDefault();
    run(async () => {
      await mark(what);
      onDone();
    });
  };

  return (
    <form onSubmit={submit}>
      <Input
        autoFocus
        aria-label="What happened?"
        placeholder="What happened?"
        className="h-7"
        value={what}
        onChange={(e) => setWhat(e.target.value)}
      />
      <RequestError className="mt-1" />
    </form>
  );
}
