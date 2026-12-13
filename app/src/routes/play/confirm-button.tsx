import type { ReactNode } from "react";
import { TipButton } from "@/components/tip-button";
import { useArmed } from "@/lib/use-armed";

/** Props for {@link ConfirmButton}. */
export interface ConfirmButtonProps {
  label: string;
  tip: string;
  /** What it says once armed, waiting for the second click. */
  confirm: string;
  icon: ReactNode;
  disabled?: boolean;
  onConfirm: () => void;
}

/** An icon button that acts on a second click, saying `confirm` between. */
export function ConfirmButton({
  label,
  tip,
  confirm,
  icon,
  disabled,
  onConfirm,
}: ConfirmButtonProps) {
  const { armed, ...handlers } = useArmed(onConfirm);
  return (
    <TipButton
      label={label}
      tip={armed ? confirm : tip}
      variant={armed ? "destructive" : "ghost"}
      size={armed ? "sm" : "icon-sm"}
      disabled={disabled}
      {...handlers}
    >
      {armed ? confirm : icon}
    </TipButton>
  );
}
