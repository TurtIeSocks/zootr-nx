import { Setup } from "@/routes/dev/tests-tab/setup";
import { useDev } from "@/stores/dev";

/** The saved test setups in one card, each applied live with a click. */
export function TestsTab() {
  return (
    <div className="flex flex-col gap-2.5">
      <SetupList />
      <NoSetups />
    </div>
  );
}

/** The setups, once there are any. */
function SetupList() {
  const names = useDev((s) => s.tests.names);

  if (!names?.length) return null;

  return (
    <ul
      aria-label="Test setups"
      className="divide-y divide-line rounded-lg border border-line bg-surface shadow-xs"
    >
      {names.map((name) => (
        <Setup key={name} name={name} />
      ))}
    </ul>
  );
}

/** The note for a config with no setups saved. */
function NoSetups() {
  const none = useDev((s) => s.tests.names?.length === 0);

  if (!none) return null;

  return (
    <p className="py-2 text-center text-[13px] text-ink-faint">
      No saved test setups. Add one under saved_tests in the config file to list
      it here
    </p>
  );
}
