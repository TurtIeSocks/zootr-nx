import { open } from "@tauri-apps/plugin-dialog";
import { FolderPlus } from "lucide-react";
import type { ComponentProps } from "react";
import { Button } from "@/components/ui/button";
import { useRequestState } from "@/lib/request";
import { useScope } from "@/lib/scope";
import { draftNow, saveDraft } from "@/stores/draft";

/** Props for {@link AddModButton}. */
type AddModProps = Pick<ComponentProps<typeof Button>, "variant">;

/** Picks a mod's folder and puts it at the bottom of the scope's list,
 * unless it's there already. */
export function AddModButton({ variant }: AddModProps) {
  const scope = useScope();
  const save = useRequestState();

  const add = () =>
    save.run(async () => {
      const path = await open({ directory: true });
      const mods = draftNow(scope).overlays;
      if (!path || mods.some((m) => m.path === path)) return;
      await saveDraft({ overlays: [...mods, { path, on: true }] }, scope);
    });

  return (
    <Button variant={variant} disabled={save.busy} onClick={add}>
      <FolderPlus /> Add mod
    </Button>
  );
}
