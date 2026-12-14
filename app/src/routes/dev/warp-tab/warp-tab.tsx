import { Places } from "@/routes/dev/warp-tab/places";

/** Teleport to an arrival point: starred, recent, then every one by area. */
export function WarpTab() {
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2.5">
      <Places />
    </div>
  );
}
