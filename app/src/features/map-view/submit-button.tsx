import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { useBusy } from "@/lib/request";
import { cn } from "@/lib/utils";

/** Props for {@link SubmitButton}. */
interface SubmitButtonProps {
  /** Off whatever the request around it says. */
  off: boolean;
  className?: string;
  children: ReactNode;
}

/** A dev card's form's submit, off while the request around it runs. */
export function SubmitButton({ off, className, children }: SubmitButtonProps) {
  const busy = useBusy();

  return (
    <Button
      type="submit"
      size="sm"
      className={cn("h-7 px-2 text-xs", className)}
      disabled={busy || off}
    >
      {children}
    </Button>
  );
}
