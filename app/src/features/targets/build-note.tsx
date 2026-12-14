import { CircleStop, Hammer, TriangleAlert } from "lucide-react";
import type { BuildStatus } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { Callout, ErrorWords } from "@/components/callout";
import { RequestError } from "@/components/request-error";
import { Badge } from "@/components/ui/badge";
import { WhyButton } from "@/components/why-button";
import { GenerateSteps } from "@/features/generate";
import { errorParts } from "@/lib/api";
import { useBusy, useRun } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import {
  rebuild,
  stale,
  stopGenerate,
  useBuild,
  useSeeds,
  useTargetRunning,
} from "@/stores/seeds";

type Kind = BuildStatus["kind"];

/** Each status's badge. */
const BADGES: Record<
  Kind,
  { label: string; variant: "green" | "gold" | "danger" }
> = {
  current: { label: "Build Current", variant: "green" },
  stale: { label: "Needs a Rebuild", variant: "gold" },
  refused: { label: "Build Refused", variant: "danger" },
  unrecorded: { label: "Build Too Old", variant: "gold" },
  unaccepted: { label: "Needs Your OK", variant: "gold" },
};

/** `text`, saying how to rebuild `byHand` before its details. */
function withHint(text: string, byHand: boolean) {
  const { said, details } = errorParts(text);
  const hint = byHand
    ? ". Rebuild it by hand, or give it a rebuild command below to rebuild it from here"
    : "";
  return [said + hint, details].filter(Boolean).join("\n\n");
}

/** A saved target's build status, for a game that bakes the hook patch in
 * when it's built: a badge, Rebuild when it has a command, what's wrong,
 * and the rebuild's steps while it runs and after. */
export function BuildNote({ name }: { name: string }) {
  return (
    <RequestProvider inline>
      <BuildDetails name={name} />
    </RequestProvider>
  );
}

/** The status itself, for {@link BuildNote}, which keeps the rebuild's
 * request through the build going away and coming back. */
function BuildDetails({ name }: { name: string }) {
  const build = useBuild(name);

  if (!build) return null;

  const { label, variant } = BADGES[build.status.kind];
  const byHand =
    stale(build) && build.status.kind !== "unaccepted" && !build.command;

  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center gap-2">
        <Badge variant={variant}>{label}</Badge>
        {build.command && <RebuildButton name={name} />}
        <StopButton name={name} />
      </div>
      {build.text && (
        <Callout
          tone={build.status.kind === "refused" ? "danger" : "gold"}
          icon={TriangleAlert}
        >
          <ErrorWords text={withHint(build.text, byHand)} />
        </Callout>
      )}
      <RebuildSteps name={name} />
      <RequestError />
    </div>
  );
}

/** Rebuilds the target from its command, off while a build runs or the game
 * has the target open. It subscribes to whether a build runs and whether
 * the target's open, and to the request around it. */
function RebuildButton({ name }: { name: string }) {
  const generating = useSeeds((s) => s.generating);

  const busy = useBusy();
  const run = useRun();
  const running = useTargetRunning(name);

  return (
    <WhyButton
      size="sm"
      variant="secondary"
      disabled={generating || busy}
      why={running && `Close ${name} first`}
      onClick={() => run(() => rebuild(name))}
    >
      <Hammer /> Rebuild
    </WhyButton>
  );
}

/** Stops the build while it's this target's. It subscribes to whether a
 * build runs, whose it is, and whether it's stopping. */
function StopButton({ name }: { name: string }) {
  const rebuilt = useSeeds((s) => s.rebuilt);
  const generating = useSeeds((s) => s.generating);
  const stopping = useSeeds((s) => s.stopping);

  if (!(generating && rebuilt === name)) return null;

  return (
    <GhostButton disabled={stopping} onClick={() => void stopGenerate()}>
      <CircleStop /> {stopping ? "Stopping" : "Stop"}
    </GhostButton>
  );
}

/** The rebuild's steps while the build is this target's. It subscribes to
 * whose build it is. */
function RebuildSteps({ name }: { name: string }) {
  const rebuilt = useSeeds((s) => s.rebuilt);

  if (rebuilt !== name) return null;

  return <GenerateSteps />;
}
