import { InlineError } from "@/components/callout";
import { useShell } from "@/stores/shell";

/** Why the apworld couldn't be saved. Subscribes to the error. */
export function ApworldError() {
  const error = useShell((s) => s.play?.play?.apworldError);

  return <InlineError error={error} />;
}
