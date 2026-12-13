import { Moon, Sun } from "lucide-react";
import { commands } from "@/bindings";
import { Tip } from "@/components/tip";
import { Button, type ButtonProps } from "@/components/ui/button";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { call } from "@/lib/api";
import { hhmm, isDay } from "@/lib/clock";
import { cn } from "@/lib/utils";
import { send, useCanSend, useDev } from "@/stores/dev";

const HOURS = Array.from({ length: 24 }, (_, hour) => hour);

/** What the game's clock reads, and the 24 hours to set it to. Gone with no
 * game to read. */
export function TimePicker() {
  return (
    <Popover>
      <Tip tip="Set the clock">
        <PopoverTrigger asChild>
          <ClockButton variant="secondary" className="gap-1.5">
            <TimeIcon />
            <CurrentTime />
          </ClockButton>
        </PopoverTrigger>
      </Tip>
      <PopoverContent className="w-auto" align="end">
        <div className="grid grid-cols-6 gap-1">
          {HOURS.map((hour) => (
            <HourButton key={hour} hour={hour}>
              {hhmm({ hour, minute: 0 })}
            </HourButton>
          ))}
        </div>
      </PopoverContent>
    </Popover>
  );
}

function CurrentTime() {
  const clock = useDev((s) => s.clock);

  if (!clock) return null;

  return hhmm(clock);
}

function TimeIcon() {
  const dayOrNull = useDev((s) => s.clock && isDay(s.clock.hour));

  if (dayOrNull === null) return null;

  return dayOrNull ? (
    <Sun aria-hidden className="size-4 shrink-0" />
  ) : (
    <Moon aria-hidden className="size-4 shrink-0" />
  );
}

function HourButton({ children, hour }: { hour: number; children: string }) {
  const active = useDev((s) => s.clock?.hour === hour);

  return (
    <ClockButton
      variant={active ? "selected" : "ghost"}
      onClick={() =>
        void send("time", `set the clock to ${children}`, () =>
          call(commands.devTime(hour)),
        )
      }
    >
      {children}
    </ClockButton>
  );
}

function ClockButton({ disabled, className, ...props }: ButtonProps) {
  const can = useCanSend();

  return (
    <Button
      size="sm"
      disabled={disabled || !can}
      className={cn("type-mono", className)}
      {...props}
    />
  );
}
