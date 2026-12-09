import { Dices } from "lucide-react";
import { useState } from "react";
import { commands } from "@/bindings";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { call } from "@/lib/api";
import { isShareCode } from "@/lib/format";
import { RequestProvider } from "@/lib/request-provider";
import { scopeOf } from "@/lib/scope";
import { digits } from "@/play/generate";
import { saveDraft } from "@/stores/draft";
import { generateRun } from "@/stores/run-play";

/** Props for the seed dialogs. */
interface SeedDialogProps {
  /** The run whose seed it makes. */
  id: string;
  open: boolean;
  onClose: () => void;
}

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
          className="-translate-y-1/2 absolute top-1/2 right-1.5"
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

/** Generates run `id`'s seed from a share code: its settings go into the
 * run first, then its seed is built from them. */
export function ShareDialog({ id, open, onClose }: SeedDialogProps) {
  return (
    <BasicDialog
      open={open}
      onClose={onClose}
      title="Paste a share code"
      description="Its settings replace this playthrough's, then its seed is generated"
    >
      <RequestProvider inline>
        <ShareForm id={id} onDone={onClose} />
      </RequestProvider>
    </BasicDialog>
  );
}

function ShareForm({ id, onDone }: { id: string; onDone: () => void }) {
  const [code, setCode] = useState("");
  return (
    <RequestForm
      submit="Generate"
      disabled={!isShareCode(code)}
      onSubmit={async () => {
        const shared = await call(commands.shareSettings(code.trim()));
        await saveDraft(() => ({ settings: shared.settings }), scopeOf(id));
        onDone();
        await generateRun(id, code.trim());
      }}
    >
      <Input
        autoFocus
        className="font-mono"
        placeholder="ZR2-…"
        aria-label="Share code"
        value={code}
        onChange={(e) => setCode(e.target.value)}
      />
    </RequestForm>
  );
}
