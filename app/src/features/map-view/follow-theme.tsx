import { GhostButton } from "@/components/buttons/ghost";
import { useUi } from "@/stores/ui";

/** The reset to the theme's surface, once a colour is picked. It subscribes
 * to whether one is. */
export function FollowTheme() {
  const picked = useUi((s) => s.mapBackground !== null);

  if (!picked) return null;

  return (
    <GhostButton
      className="self-end"
      onClick={() => useUi.setPath("mapBackground", null)}
    >
      Follow the theme
    </GhostButton>
  );
}
