import type { ComponentProps } from "react";
import { fieldClass } from "@/components/styles";
import { cn } from "@/lib/utils";

/** The browser's own select, outlined like every text field. */
export function NativeSelect({
  className,
  ...props
}: ComponentProps<"select">) {
  return (
    <select className={cn(fieldClass, "h-8 px-2", className)} {...props} />
  );
}
