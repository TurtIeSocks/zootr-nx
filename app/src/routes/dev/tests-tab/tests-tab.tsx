import { Setup } from "@/routes/dev/tests-tab/setup";
import { useDev } from "@/stores/dev";

/** The saved test setups in one card, each applied live with a click. */
export function TestsTab() {
  const names = useDev((s) => s.tests.names);

  return (
    <div className="flex flex-col gap-2.5">
      {!!names?.length && (
        <ul
          aria-label="Test setups"
          className="divide-y divide-line rounded-lg border border-line bg-surface shadow-xs"
        >
          {names.map((name) => (
            <Setup key={name} name={name} />
          ))}
        </ul>
      )}
      {names?.length === 0 && (
        <p className="py-2 text-center text-[13px] text-ink-faint">
          No saved test setups. Add one under saved_tests in the config file to
          list it here
        </p>
      )}
    </div>
  );
}
