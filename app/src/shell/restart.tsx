import { Download } from "lucide-react";
import { useNewer, useRestart } from "@/features/update";
import { CLOSE_GAME } from "@/lib/config";
import type { Release } from "@/lib/release";
import { Item } from "@/shell/item";
import { useSeeds } from "@/stores/seeds";
import { useUpdate } from "@/stores/update";

/** The first line when an update is ready. It reads the newer release, so
 * one arriving or skipped draws it alone. */
export function Restart({ close }: { close: () => void }) {
  const release = useNewer();

  return release && <RestartLine release={release} close={close} />;
}

/** The line itself, with the install's progress and what blocks it. */
function RestartLine({
  release,
  close,
}: {
  release: Release;
  close: () => void;
}) {
  const update = useUpdate((s) => s.installable);
  const progress = useUpdate((s) => s.progress);
  const running = useSeeds((s) => s.running);

  const go = useRestart(release.version);

  if (!update) return null;

  return (
    <Item
      icon={<Download aria-hidden />}
      hint={progress ? "Installing…" : `v${release.version}`}
      why={progress ? "Installing" : running && CLOSE_GAME}
      onClick={() => {
        void go();
        close();
      }}
    >
      Restart to update
    </Item>
  );
}
