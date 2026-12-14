import { Eye, EyeOff } from "lucide-react";
import { GhostIconButton } from "@/components/buttons/ghost";
import { useShell } from "@/stores/shell";

/** The button that shows or hides the room's password. Subscribes to
 * whether it shows. */
export function RevealPassword() {
  const [shown, setShown] = useShell.usePath("play.play.passwordShown", false);

  return (
    <GhostIconButton
      className="absolute inset-y-0 right-1 my-auto"
      aria-label={shown ? "Hide password" : "Show password"}
      aria-pressed={shown}
      onClick={() => setShown(!shown)}
    >
      {shown ? <EyeOff /> : <Eye />}
    </GhostIconButton>
  );
}
