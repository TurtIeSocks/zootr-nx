import { Check, Copy, Gamepad2, Globe, Lock } from "lucide-react";
import { type ReactNode, useState } from "react";
import { InlineError } from "@/components/callout";
import { Button } from "@/components/ui/button";
import { useRequestState } from "@/lib/request";
import { runOf, useScope } from "@/lib/scope";
import { cn } from "@/lib/utils";
import { NewRunDialog } from "@/playthroughs/new-run-dialog";
import { draftNow, saveDraft } from "@/stores/draft";
import { useRuns } from "@/stores/runs";

/** Copies the draft of the run around the caller to the defaults: every
 * field a run keeps its own of. */
function copyToDefaults(run: string) {
  const { settings, place, colors, audio, overlays, no_randomizer_tab } =
    draftNow({ Run: run });
  return saveDraft(
    { settings, place, colors, audio, overlays, no_randomizer_tab },
    "Global",
  ).then(() => "Copied");
}

/** `Dec 6`, for when a run started. */
const day = (seconds: number) =>
  new Date(seconds * 1000).toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
  });

/** How each variant looks: its icon, and its colors. */
const LOOKS = {
  defaults: { Icon: Globe, className: "bg-info-soft text-info-ink" },
  run: {
    Icon: Gamepad2,
    className:
      "border border-line bg-surface text-ink-muted [&>svg]:text-primary-ink [&_b]:text-ink",
  },
  locked: {
    Icon: Lock,
    className: "bg-surface-sunken text-ink-muted [&_b]:text-ink",
  },
} as const;

/** Props for {@link ScopeBanner}. */
interface ScopeBannerProps {
  /** The page stays editable in a started run, so it reads as one not
   * started (Colors and Audio, applied to the run). */
  editable?: boolean;
}

/** The line above a settings page's head saying whose settings it edits:
 * the defaults, one playthrough not started (with Copy to defaults), or a
 * started one the page is locked for. */
export function ScopeBanner({ editable }: ScopeBannerProps) {
  const id = runOf(useScope());
  const named = useRuns((s) => s.rows.find((r) => r.run.id === id)?.run.name);
  const state = useRuns((s) => s.rows.find((r) => r.run.id === id)?.state);
  const since = useRuns(
    (s) => s.rows.find((r) => r.run.id === id)?.run.started,
  );
  const copy = useRequestState({ inline: true });
  const [asking, setAsking] = useState(false);
  if (id === null) {
    return (
      <Banner look="defaults">
        <b>Defaults.</b> New playthroughs start from these. Playthroughs you
        already made keep their own.
      </Banner>
    );
  }
  const name = named ?? "this playthrough";
  const started = state === "started";
  if (started && !editable) {
    return (
      <>
        <Banner
          look="locked"
          action={
            <Button variant="secondary" onClick={() => setAsking(true)}>
              <Copy /> New playthrough with these
            </Button>
          }
        >
          <b>Locked{since ? ` since ${day(since)}` : ""}.</b> {name} has
          started, so its seed can't change.
        </Banner>
        <NewRunDialog
          open={asking}
          onClose={() => setAsking(false)}
          from={id}
        />
      </>
    );
  }
  const use = started
    ? "Apply to This Run to use a change."
    : state === "ready"
      ? "Generate again to use a change."
      : "";
  return (
    <Banner
      look="run"
      action={
        <Button
          variant="ghost"
          size="sm"
          disabled={copy.busy}
          onClick={() => copy.run(() => copyToDefaults(id))}
        >
          {copy.said?.ok ? (
            <>
              <Check /> {copy.said.text}
            </>
          ) : (
            "Copy to defaults"
          )}
        </Button>
      }
      error={copy.error}
    >
      <b>Only {name}.</b> Your defaults stay as they are. {use}
    </Banner>
  );
}

/** Props for {@link Banner}. */
interface BannerProps {
  look: keyof typeof LOOKS;
  action?: ReactNode;
  error?: string;
  children: ReactNode;
}

/** One banner: an icon, a sentence with its bold lead-in, an action. */
function Banner({ look, action, error, children }: BannerProps) {
  const { Icon, className } = LOOKS[look];
  return (
    <div className="flex flex-col gap-2">
      <div
        role="note"
        className={cn(
          "flex items-center gap-3 rounded-lg py-2.5 pr-2.5 pl-3.5 text-[13px] leading-[18px] [&>svg]:size-4 [&>svg]:shrink-0 [&_b]:font-semibold",
          className,
        )}
      >
        <Icon aria-hidden />
        <p className="min-w-0 flex-1">{children}</p>
        {action}
      </div>
      <InlineError error={error} />
    </div>
  );
}
