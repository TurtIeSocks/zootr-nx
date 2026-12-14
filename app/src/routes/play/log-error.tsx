import { InlineError } from "@/components/callout";
import { useShell } from "@/stores/shell";

/** Why the log couldn't be copied. Subscribes to the error. */
export function LogError() {
  const error = useShell((s) => s.play?.play?.apLogError);

  return <InlineError className="px-4 pb-2" error={error} />;
}
