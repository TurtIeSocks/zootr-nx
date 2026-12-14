import { Dices } from "lucide-react";
import { useState } from "react";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { digits } from "@/features/generate";
import { RequestProvider } from "@/lib/request-provider";
import type { SeedDialogProps } from "@/routes/play/dialog-props";
import { generateRun } from "@/stores/run-play";

/** Generates run `id`'s seed from a number typed in, or rolled. */
export function SeedDialog({ id, open, onClose }: SeedDialogProps) {
  return (
    <BasicDialog
      open={open}
      onClose={onClose}
      title="Generate with a seed"
      description="The same seed and settings make the same placements"
    >
      <RequestProvider inline>
        <SeedForm id={id} onDone={onClose} />
      </RequestProvider>
    </BasicDialog>
  );
}

function SeedForm({ id, onDone }: { id: string; onDone: () => void }) {
  const [seed, setSeed] = useState("");

  return (
    <RequestForm
      submit="Generate"
      disabled={!seed}
      onSubmit={async () => {
        onDone();
        await generateRun(id, seed);
      }}
    >
      <div className="relative">
        <Input
          clearable={false}
          autoFocus
          className="h-10 pr-10 font-mono text-[15px]"
          placeholder="A whole number"
          aria-label="Seed"
          value={seed}
          onChange={(e) => setSeed(digits(e.target.value))}
        />
        {/* A plain button: the form's would send it. */}
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-label="Roll a seed"
          className="absolute inset-y-0 right-1.5 my-auto"
          onClick={() =>
            setSeed(String(Math.floor(Math.random() * Number.MAX_SAFE_INTEGER)))
          }
        >
          <Dices />
        </Button>
      </div>
    </RequestForm>
  );
}
