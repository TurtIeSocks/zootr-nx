import { ArrowDownUp } from "lucide-react";
import type React from "react";
import { GhostButton } from "@/components/buttons/ghost";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { type ActorSort, useUi } from "@/stores/ui";

/** Each order and what the menu calls it. */
const ORDERS: { id: ActorSort; label: string }[] = [
  { id: "distance", label: "Distance" },
  { id: "az", label: "A–Z" },
  { id: "visibility", label: "Visibility" },
];

const isSort = (v: string): v is ActorSort => ORDERS.some((o) => o.id === v);

/** Picks the actor list's order, kept between visits. */
export function SortMenu() {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <SortButton />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <SortChoices />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** The menu's button, naming the order picked. */
function SortButton(props: React.ComponentProps<typeof GhostButton>) {
  const sort = useUi((s) => s.dev.actors.sort);

  const label = ORDERS.find((o) => o.id === sort)?.label ?? sort;

  return (
    <GhostButton aria-label={`Sort: ${label}`} {...props}>
      <ArrowDownUp />
      {label}
    </GhostButton>
  );
}

/** Each order, the picked one marked. */
function SortChoices() {
  const sort = useUi((s) => s.dev.actors.sort);

  return (
    <DropdownMenuRadioGroup
      value={sort}
      onValueChange={(v) => isSort(v) && useUi.setPath("dev.actors.sort", v)}
    >
      {ORDERS.map((o) => (
        <DropdownMenuRadioItem key={o.id} value={o.id}>
          {o.label}
        </DropdownMenuRadioItem>
      ))}
    </DropdownMenuRadioGroup>
  );
}
