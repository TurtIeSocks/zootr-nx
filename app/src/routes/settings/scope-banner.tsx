import { Check, Copy, Gamepad2, Globe, Lock } from "lucide-react";
import { type ReactNode, useEffect } from "react";
import { GhostButton } from "@/components/buttons/ghost";
import { InlineError } from "@/components/callout";
import { Button } from "@/components/ui/button";
import { NewRunDialog } from "@/features/runs";
import { useRequestState } from "@/lib/request";
import { runOf, useScope } from "@/lib/scope";
import { cn } from "@/lib/utils";
import { draftNow, saveDraft } from "@/stores/draft";
import { useRuns } from "@/stores/runs";
import { useShell } from "@/stores/shell";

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
  const copy = useRequestState({ inline: true });

  const id = runOf(useScope());

  const state = useRuns((s) => s.rows.find((r) => r.run.id === id)?.state);

  const started = state === "started";

  // The New playthrough dialog closes with the banner.
  useEffect(
    () => () => useShell.setPath("settings.scope.asking", undefined),
    [],
  );

  if (id === null) {
    return (
      <Banner look="defaults">
        <b>Defaults.</b> New playthroughs start from these. Playthroughs you
        already made keep their own.
      </Banner>
    );
  }

  if (started && !editable) {
    return (
      <>
        <Banner
          look="locked"
          action={
            <Button
              variant="secondary"
              onClick={() => useShell.setPath("settings.scope.asking", true)}
            >
              <Copy /> New playthrough with these
            </Button>
          }
        >
          <b>
            Locked
            <Since id={id} />.
          </b>{" "}
          <RunName id={id} /> has started, so its seed can't change.
        </Banner>
        <AskNewRun from={id} />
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
        <GhostButton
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
        </GhostButton>
      }
      error={copy.error}
    >
      <b>
        Only <RunName id={id} />.
      </b>{" "}
      Your defaults stay as they are. {use}
    </Banner>
  );
}

/** The dialog that starts a playthrough from the run's settings. Subscribes
 * to whether it's open. */
function AskNewRun({ from }: { from: string }) {
  const asking = useShell((s) => s.settings?.scope?.asking ?? false);

  return (
    <NewRunDialog
      open={asking}
      onClose={() => useShell.setPath("settings.scope.asking", false)}
      from={from}
    />
  );
}

/** The run's name, or "this playthrough" while it has none. Subscribes to
 * the run's name. */
function RunName({ id }: { id: string }) {
  const named = useRuns((s) => s.rows.find((r) => r.run.id === id)?.run.name);

  return named ?? "this playthrough";
}

/** When the run started, as " since Dec 6", or nothing before it did.
 * Subscribes to the run's start. */
function Since({ id }: { id: string }) {
  const since = useRuns(
    (s) => s.rows.find((r) => r.run.id === id)?.run.started,
  );

  return since ? ` since ${day(since)}` : "";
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
