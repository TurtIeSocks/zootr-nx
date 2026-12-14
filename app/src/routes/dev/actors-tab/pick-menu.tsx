import type { LucideIcon } from "lucide-react";
import type React from "react";
import type { ReactNode } from "react";
import { GhostButton } from "@/components/buttons/ghost";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useUi } from "@/stores/ui";

/** The actor list's settings a menu picks, kept between visits. */
type PickPath = "dev.actors.sort" | "dev.actors.show";

/** A setting's choices and what the menu calls each. */
export type Choices = { id: string; label: string }[];

/** Props for {@link PickMenu}. */
interface PickMenuProps {
  path: PickPath;
  /** What the button's name starts with: "Sort", "Show". */
  what: string;
  icon: LucideIcon;
  choices: Choices;
  /** Actions under the choices, past a separator. */
  children?: ReactNode;
}

/** A button naming the choice picked for `path`, opening a menu of the
 * choices, then any actions. */
export function PickMenu({
  path,
  what,
  icon,
  choices,
  children,
}: PickMenuProps) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <PickButton path={path} what={what} icon={icon} choices={choices} />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <PickChoices path={path} choices={choices} />
        {children && <DropdownMenuSeparator />}
        {children}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** The menu's button, naming the choice picked. Takes the trigger's
 * props. */
function PickButton({
  path,
  what,
  icon: Icon,
  choices,
  ...props
}: Omit<PickMenuProps, "children"> & React.ComponentProps<typeof GhostButton>) {
  const [picked] = useUi.usePath(path);

  const label = choices.find((c) => c.id === picked)?.label ?? picked;

  return (
    <GhostButton aria-label={`${what}: ${label}`} {...props}>
      <Icon />
      {label}
    </GhostButton>
  );
}

/** Each choice, the picked one marked. */
function PickChoices({
  path,
  choices,
}: Pick<PickMenuProps, "path" | "choices">) {
  const [picked, setPicked] = useUi.usePath(path);

  return (
    <DropdownMenuRadioGroup
      value={picked}
      onValueChange={(v) => {
        const choice = choices.find((c) => c.id === v);
        if (choice) setPicked(choice.id as typeof picked);
      }}
    >
      {choices.map((c) => (
        <DropdownMenuRadioItem key={c.id} value={c.id}>
          {c.label}
        </DropdownMenuRadioItem>
      ))}
    </DropdownMenuRadioGroup>
  );
}
