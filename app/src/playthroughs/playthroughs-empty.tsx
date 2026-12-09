import {
  Gamepad2,
  Globe,
  Plus,
  SlidersHorizontal,
  Sparkles,
} from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { openSettings } from "@/stores/shell";

/** The three steps, in order. */
const STEPS: { icon: ReactNode; title: string; text: string }[] = [
  {
    icon: <SlidersHorizontal />,
    title: "Pick settings",
    text: "Start from your defaults, a favorite, or an Archipelago slot. Change anything until you first play.",
  },
  {
    icon: <Sparkles />,
    title: "Generate",
    text: "Builds a seed for this playthrough alone and installs it on its target.",
  },
  {
    icon: <Gamepad2 />,
    title: "Play",
    text: "Its save and tracker stay with it. Settings lock once you start, so the seed stays fair.",
  },
];

/** The first thing a new user sees: what a playthrough is, in three
 * steps, and a way to make one. */
export function PlaythroughsEmpty({ onNew }: { onNew: () => void }) {
  return (
    <section className="flex flex-col items-center gap-6 rounded-xl border border-line bg-surface px-6 pt-12 pb-8 text-center shadow-sm">
      <div>
        <h1 className="type-display-lg text-[30px] leading-9">
          Start your first playthrough
        </h1>
        <p className="mx-auto mt-2 max-w-[46ch] text-pretty text-[14px] text-ink-muted leading-[21px]">
          A playthrough is one seed with its own save. Keep as many as you like:
          switching between them never touches another one's progress.
        </p>
      </div>
      <ol className="grid w-full grid-cols-3 gap-3 text-left">
        {STEPS.map((s, i) => (
          <li
            key={s.title}
            className="flex flex-col gap-1.5 rounded-lg bg-surface-sunken p-4"
          >
            <span className="mb-1 grid size-8 place-items-center rounded-md bg-surface text-primary-ink shadow-[var(--shadow-xs),0_0_0_1px_var(--line)] [&_svg]:size-4">
              {s.icon}
            </span>
            <b className="font-semibold text-sm">
              <span className="font-medium text-ink-faint">{i + 1}. </span>
              {s.title}
            </b>
            <p className="text-pretty text-[12.5px] text-ink-muted leading-[18px]">
              {s.text}
            </p>
          </li>
        ))}
      </ol>
      <div className="flex gap-2">
        <Button size="lg" onClick={onNew}>
          <Plus />
          New playthrough
        </Button>
        <Button
          size="lg"
          variant="secondary"
          onClick={() => openSettings(undefined, null)}
        >
          <Globe />
          Review defaults
        </Button>
      </div>
    </section>
  );
}
