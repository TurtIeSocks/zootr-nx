import { Star } from "lucide-react";
import { cn } from "@/lib/utils";

/** Props for {@link HeroStar}. */
interface HeroStarProps {
  className?: string;
}

/** ★ for a check on the Way of the Hero. */
export function HeroStar({ className }: HeroStarProps) {
  return (
    <Star
      aria-label="Way of the Hero"
      className={cn("size-3.5 shrink-0 fill-gold text-gold", className)}
    />
  );
}
