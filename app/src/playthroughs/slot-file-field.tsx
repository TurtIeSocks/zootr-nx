import { open as pickFile } from "@tauri-apps/plugin-dialog";
import { FileUp, FolderOpen, X } from "lucide-react";
import { useId } from "react";
import { CutText } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { useRequest } from "@/lib/request";
import { useApznxDrop } from "@/play/use-apznx-drop";

/** Props for {@link SlotFileField}. */
interface SlotFileFieldProps {
  /** The slot's `.apznx`, or "" for none. */
  file: string;
  onChange: (file: string) => void;
}

/** The last part of a path. */
const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;

/** An Archipelago slot file to drop on the window or browse for, which
 * turns the new playthrough into an Archipelago one. Call it inside a
 * request: a picker that fails says why there. */
export function SlotFileField({ file, onChange }: SlotFileFieldProps) {
  const title = useId();
  const { busy, run } = useRequest();
  const over = useApznxDrop(onChange);
  const browse = () =>
    run(async () => {
      const path = await pickFile({
        defaultPath: file || undefined,
        filters: [{ name: "Archipelago seed", extensions: ["apznx"] }],
      });
      if (typeof path === "string" && path) onChange(path);
    });
  return (
    <section className="flex flex-col gap-2" aria-labelledby={title}>
      <h3 id={title} className="font-medium text-sm">
        Archipelago (Optional)
      </h3>
      <div
        data-over={over}
        className="flex items-center gap-3 rounded-md border-[1.5px] border-control-border border-dashed bg-surface-sunken p-3 transition-colors duration-(--duration-fast) data-[over=true]:border-focus data-[over=true]:border-solid data-[over=true]:bg-primary-soft"
      >
        <span className="grid size-9 shrink-0 place-items-center rounded-md bg-surface text-ink-muted shadow-[var(--shadow-xs),0_0_0_1px_var(--line)] [&_svg]:size-4">
          <FileUp />
        </span>
        <CutText
          className="min-w-0 flex-1 text-[13px]"
          text={file ? fileName(file) : "Drop a slot's .apznx here"}
        />
        {file && (
          <Button
            type="button"
            variant="ghost"
            size="icon-sm"
            aria-label="Remove Slot File"
            onClick={() => onChange("")}
          >
            <X />
          </Button>
        )}
        <Button
          type="button"
          variant="secondary"
          disabled={busy}
          onClick={browse}
        >
          <FolderOpen />
          Browse…
        </Button>
      </div>
      <p className="text-ink-muted text-xs">
        A slot file makes this an Archipelago run, and its settings come from
        the file. Leave it empty for a Standard run.
      </p>
    </section>
  );
}
