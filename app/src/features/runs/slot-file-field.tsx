import { open as pickFile } from "@tauri-apps/plugin-dialog";
import { FileUp, FolderOpen, X } from "lucide-react";
import { CutText } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { useApznxDrop } from "@/features/generate";
import { useRequest } from "@/lib/request";

/** Props for {@link SlotFileField}. */
interface SlotFileFieldProps {
  /** The slot's `.apznx`, or "" for none. */
  file: string;
  onChange: (file: string) => void;
}

/** The last part of a path. */
const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;

/** An Archipelago slot file to drop on the window or browse for. Call it
 * inside a request: a picker that fails says why there. */
export function SlotFileField({ file, onChange }: SlotFileFieldProps) {
  const over = useApznxDrop(onChange);
  return (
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
      <BrowseButton file={file} onChange={onChange} />
    </div>
  );
}

/** The button that picks a slot file. Subscribes to the request it runs
 * in, which it is off for while the picker is open. */
function BrowseButton({ file, onChange }: SlotFileFieldProps) {
  const { busy, run } = useRequest();
  const browse = () =>
    run(async () => {
      const path = await pickFile({
        defaultPath: file || undefined,
        filters: [{ name: "Archipelago seed", extensions: ["apznx"] }],
      });
      if (typeof path === "string" && path) onChange(path);
    });
  return (
    <Button type="button" variant="secondary" disabled={busy} onClick={browse}>
      <FolderOpen />
      Browse…
    </Button>
  );
}
