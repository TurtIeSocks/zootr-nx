import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { useItems } from "@/stores/items";
import { set } from "./set";

/** Whether each section draws its title. */
export function Titles() {
  return (
    <div className="flex items-center justify-between gap-2">
      <Label htmlFor="items-titles">Section titles</Label>
      <TitlesSwitch />
    </div>
  );
}

/** The switch itself. Subscribes to whether titles show. */
function TitlesSwitch() {
  const titles = useItems((s) => s.options.titles);

  return (
    <Switch
      id="items-titles"
      checked={titles}
      onCheckedChange={(titles) => set({ titles })}
    />
  );
}
