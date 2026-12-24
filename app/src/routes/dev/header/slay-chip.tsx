import { Swords } from "lucide-react";
import { Tip } from "@/components/tip";
import { Chip } from "@/routes/dev/header/chip";
import { send, slay, useDev } from "@/stores/dev";

/** Turns Slay enemies on or off, showing whether it runs. */
export function SlayChip() {
  const on = useDev((s) => s.slaying);

  return (
    <Tip tip="Slay enemies: kills every enemy that comes near Link" wrap>
      <Chip
        label="Slay enemies"
        icon={Swords}
        on={on}
        onClick={() =>
          send("slay", `turn Slay enemies ${on ? "off" : "on"}`, async () => {
            const now = await slay(!on);
            return now.on
              ? "Slay enemies on"
              : `Slay enemies off, ${now.killed} killed`;
          })
        }
      />
    </Tip>
  );
}
