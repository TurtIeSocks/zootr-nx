import { Button, type ButtonProps } from "../ui/button";

/**
 * Wrapper around {@link Button} for use with ghost style buttons
 *
 * Title prop becomes `aria-label`
 */
export type GhostButtonProps = Omit<
  ButtonProps,
  "size" | "variant" | "aria-label"
>;

export function GhostIconButton(props: GhostButtonProps) {
  return <BaseGhostButton size="icon-xs" {...props} />;
}

export function GhostButton(props: GhostButtonProps) {
  return <BaseGhostButton size="sm" {...props} />;
}

function BaseGhostButton({ title, ...props }: ButtonProps) {
  return <Button variant="ghost" aria-label={title} {...props} />;
}
