import { ListTree } from "lucide-react";
import { GhostButton } from "@/components/buttons/ghost";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import type { Kind } from "@/routes/dev/shared/stars";
import { useDev } from "@/stores/dev";

/** Props for {@link CommonMenu}. */
interface CommonMenuProps {
  kind: Kind;
  /** Takes the game's name for the one picked. */
  onPick: (name: string) => void;
}

/** A button opening the names of `kind` worth keeping at hand, each by a
 * plain name. */
export function CommonMenu(props: CommonMenuProps) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <GhostButton>
          <ListTree />
          Common
        </GhostButton>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <CommonGroups {...props} />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** The menu's names, under their headings. */
function CommonGroups({ kind, onPick }: CommonMenuProps) {
  const groups = useDev((s) => s.options.common[kind]);

  return groups.map(({ title, names }) => (
    <DropdownMenuGroup key={title} aria-label={title}>
      <DropdownMenuLabel>{title}</DropdownMenuLabel>
      {names.map(({ label, name }) => (
        <DropdownMenuItem key={name} onSelect={() => onPick(name)}>
          {label}
        </DropdownMenuItem>
      ))}
    </DropdownMenuGroup>
  ));
}
