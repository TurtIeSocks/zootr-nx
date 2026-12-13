import { Button, type ButtonProps } from "../ui/button";

/** Props for the ghost buttons: {@link Button}'s, less the two they set. */
export type GhostButtonProps = Omit<ButtonProps, "size" | "variant">;

export function GhostIconButton(props: GhostButtonProps) {
  return <BaseGhostButton size="icon-xs" {...props} />;
}

export function GhostButton(props: GhostButtonProps) {
  return <BaseGhostButton size="sm" {...props} />;
}

function BaseGhostButton(props: ButtonProps) {
  return <Button variant="ghost" {...props} />;
}
