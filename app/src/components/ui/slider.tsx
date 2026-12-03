import { Slider as SliderPrimitive } from "radix-ui";
import type * as React from "react";
import { cn } from "@/lib/utils";

/** A 4px track with a 14px thumb, filled up to the value. */
function Slider({
  className,
  // The thumb is what carries `role="slider"`, so the name the caller gives
  // the slider goes on the thumb rather than the unlabelled track.
  "aria-label": label,
  "aria-labelledby": labelledby,
  ...props
}: React.ComponentProps<typeof SliderPrimitive.Root>) {
  return (
    <SliderPrimitive.Root
      data-slot="slider"
      className={cn(
        "relative flex h-5 w-full touch-none select-none items-center data-[disabled]:cursor-not-allowed data-[disabled]:opacity-50",
        className,
      )}
      {...props}
    >
      <SliderPrimitive.Track
        data-slot="slider-track"
        className="relative h-1 grow overflow-hidden rounded-full bg-surface-sunken shadow-[inset_0_0_0_1px_var(--control-border)]"
      >
        <SliderPrimitive.Range
          data-slot="slider-range"
          className="absolute h-full bg-primary"
        />
      </SliderPrimitive.Track>
      <SliderPrimitive.Thumb
        data-slot="slider-thumb"
        aria-label={label}
        aria-labelledby={labelledby}
        className="block size-3.5 cursor-pointer rounded-full bg-thumb shadow-sm outline-none ring-primary/40 transition-[box-shadow] duration-(--duration-fast) focus-visible:ring-4 data-[disabled]:cursor-not-allowed"
      />
    </SliderPrimitive.Root>
  );
}

export { Slider };
