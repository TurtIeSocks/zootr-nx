import { Loader2 } from "lucide-react";
import { useEffect } from "react";
import { Field } from "@/components/field";
import { PathInput, type PathInputProps } from "@/components/path-input";
import { Button } from "@/components/ui/button";
import type { AppField } from "@/lib/app-fields";
import { useRequestState } from "@/lib/request";
import { useShell } from "@/stores/shell";

/** Props for {@link SavedPath}. */
export interface SavedPathProps
  extends Pick<PathInputProps, "pick" | "extensions" | "placeholder"> {
  field: AppField;
  /** The path saved now, or null for none. */
  saved: string | null;
  /** Saves the path, null once the field is cleared. */
  save: (path: string | null) => Promise<unknown>;
  /** The button's words while it saves. */
  saving?: string;
  /** Under the field once nothing failed: what the saved path holds. */
  status?: React.ReactNode;
}

/** A path field starting from the saved one, with Save. Clearing it and
 * saving saves none. Key it by `saved` to start again on each save. */
export function SavedPath({
  field,
  saved,
  save,
  saving = "Saving",
  status,
  ...input
}: SavedPathProps) {
  // What was typed starts again when the field goes.
  useEffect(
    () => () => useShell.setPath("pages.targets.gamePath", undefined),
    [],
  );

  return (
    <div className="flex flex-col gap-1.5">
      <Field
        id={field.id}
        label={field.label}
        help={field.help}
        hint={field.description}
      >
        <div className="flex gap-2">
          <TypedPath {...input} id={field.id} saved={saved} />
          <SaveButton saved={saved} save={save} saving={saving} />
        </div>
      </Field>
      {status}
    </div>
  );
}

/** The path typed now, the saved one until something is typed. */
const useTyped = (saved: string | null) =>
  useShell((s) => s.pages?.targets?.gamePath ?? saved ?? "");

/** Props for {@link TypedPath}. */
interface TypedPathProps extends Omit<PathInputProps, "value" | "onChange"> {
  saved: string | null;
}

/** The input, showing the path typed. Subscribes to it. */
function TypedPath({ saved, ...input }: TypedPathProps) {
  const path = useTyped(saved);

  return (
    <PathInput
      {...input}
      value={path}
      onChange={(p) => useShell.setPath("pages.targets.gamePath", p)}
    />
  );
}

/** Props for {@link SaveButton}. */
type SaveButtonProps = Pick<SavedPathProps, "saved" | "save" | "saving">;

/** Saves the path typed, off while it's the saved one or a save runs. It
 * keeps the request itself. Subscribes to the path typed. */
function SaveButton({ saved, save, saving }: SaveButtonProps) {
  const path = useTyped(saved);

  const request = useRequestState();

  return (
    <Button
      onClick={() => request.run(() => save(path.trim() || null))}
      disabled={request.busy || path === (saved ?? "")}
    >
      {request.busy && <Loader2 className="animate-spin" />}
      {request.busy ? saving : "Save"}
    </Button>
  );
}
