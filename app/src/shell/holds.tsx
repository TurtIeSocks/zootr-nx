import { useRoute } from "@/stores/route";

/** What the zip holds, as the dialog lists it. */
const HOLDS = [
  "The app's version, your system and the page you're on",
  "Your installed seed's settings and its share line",
  "The seed's spoiler",
  "The app log, the last generate log and the last live log",
  "Your save's slots and options, never the account",
];

/** What the zip holds about a run, as the dialog lists it. */
const RUN_HOLDS = [
  "The app's version, your system and the page you're on",
  "This run's seed settings and its share line",
  "The seed's spoiler",
  "This run's logs",
  "This run's save slots and options, never the account",
];

/** What the zip holds, for the page showing. */
export function Holds() {
  return (
    <div className="text-[13px] text-ink-muted">
      <p>The report holds:</p>
      <HoldList />
    </div>
  );
}

/** The lines, for the page showing: a run's own, or the app's outside
 * one. */
function HoldList() {
  const outside = useRoute((s) => s.run === null);

  return (
    <ul className="mt-1 list-disc pl-5">
      {(outside ? HOLDS : RUN_HOLDS).map((h) => (
        <li key={h}>{h}</li>
      ))}
    </ul>
  );
}
