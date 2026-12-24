import { Download } from "lucide-react";
import { WhyButton } from "@/components/why-button";
import { install, useBench } from "@/stores/bench";
import { useSeeds } from "@/stores/seeds";

/** Generates and installs the bench seed with its settings, as Generate
 * does. It subscribes to whether a shuffle or a generate runs. */
export function InstallButton() {
  const shuffling = useBench((s) => s.shuffling);
  const generating = useSeeds((s) => s.busy);

  const why = shuffling
    ? "Shuffling…"
    : generating
      ? "Something is installing"
      : undefined;

  return (
    <WhyButton
      size="sm"
      variant="secondary"
      why={why}
      tip="Installs this seed with the logic the app started with, not the logic files as they are now"
      onClick={() => void install()}
    >
      <Download />
      Install this seed
    </WhyButton>
  );
}
