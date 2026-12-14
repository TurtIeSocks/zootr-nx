import { Loader2 } from "lucide-react";
import { useState } from "react";
import { Field } from "@/components/field";
import { PathInput, type PathInputProps } from "@/components/path-input";
import { Button } from "@/components/ui/button";
import type { AppField } from "@/lib/app-fields";
import { useRequestState } from "@/lib/request";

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
  // biome-ignore lint/plugin/subscriptionLands: the input writes the path and Save reads it; they are siblings, so the state lives above both.
  const [path, setPath] = useState(saved ?? "");

  return (
    <div className="flex flex-col gap-1.5">
      <Field
        id={field.id}
        label={field.label}
        help={field.help}
        hint={field.description}
      >
        <div className="flex gap-2">
          <PathInput {...input} id={field.id} value={path} onChange={setPath} />
          <SaveButton path={path} saved={saved} save={save} saving={saving} />
        </div>
      </Field>
      {status}
    </div>
  );
}

/** Props for {@link SaveButton}. */
interface SaveButtonProps
  extends Pick<SavedPathProps, "saved" | "save" | "saving"> {
  /** The path typed now. */
  path: string;
}

/** Saves the path typed, off while it's the saved one or a save runs. It
 * keeps the request itself. */
function SaveButton({ path, saved, save, saving }: SaveButtonProps) {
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
