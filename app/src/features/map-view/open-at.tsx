import { FileSymlink } from "lucide-react";
import { type At, commands } from "@/bindings";
import { Button } from "@/components/ui/button";
import { call } from "@/lib/api";
import { useRequest } from "@/lib/request";

/** Props for {@link OpenAt}. */
interface OpenAtProps {
  at: At;
  /** The solver's source, by its path under the checkout, not a data
   * file. */
  code?: boolean;
  /** Offers to open it: the logic is the checkout's on disk. */
  disk: boolean;
}

/** Where a line is written, `path:line`, and a button that opens it there
 * with the editor command. */
export function OpenAt({ at, code = false, disk }: OpenAtProps) {
  const where = `${at.path}:${at.line}`;

  return (
    <span className="inline-flex max-w-full items-center gap-1 align-middle">
      <span className="truncate font-mono text-[11px] text-ink-faint">
        {where}
      </span>
      {disk && <OpenButton at={at} code={code} where={where} />}
    </span>
  );
}

/** The button that opens `at` in the editor, off while an open or an
 * override runs. It subscribes to the request around it. */
function OpenButton({
  at,
  code,
  where,
}: {
  at: At;
  code: boolean;
  where: string;
}) {
  const request = useRequest();

  return (
    <Button
      size="icon-sm"
      variant="ghost"
      className="size-5 shrink-0"
      aria-label={`Open ${where}`}
      disabled={request.busy}
      onClick={() =>
        request.run(() => call(commands.devOpen(at.path, at.line, code)))
      }
    >
      <FileSymlink className="size-3.5" />
    </Button>
  );
}
