import { Input } from "@/components/ui/input";
import { useShell } from "@/stores/shell";

/** The name dialog's name. Subscribes to the draft. */
export function NameBox() {
  const name = useShell((s) => s.play?.generate?.name?.name ?? "");

  return (
    <Input
      clearable={false}
      autoFocus
      aria-label="Name"
      placeholder="Name"
      value={name}
      onChange={(e) =>
        useShell.setPath("play.generate.name.name", e.target.value)
      }
    />
  );
}
