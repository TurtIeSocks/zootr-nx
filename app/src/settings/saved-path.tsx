import { Loader2 } from "lucide-react";
import { useState } from "react";
import { InlineError } from "@/components/callout";
import { Field } from "@/components/field";
import { PathInput, type PathInputProps } from "@/components/path-input";
import { Button } from "@/components/ui/button";
import { useRequestState } from "@/lib/request";
import type { AppField } from "@/settings/app-fields";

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
  const [path, setPath] = useState(saved ?? "");
  const request = useRequestState();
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
          <Button
            onClick={() => request.run(() => save(path.trim() || null))}
            disabled={request.busy || path === (saved ?? "")}
          >
            {request.busy && <Loader2 className="animate-spin" />}
            {request.busy ? saving : "Save"}
          </Button>
        </div>
      </Field>
      {request.error ? <InlineError error={request.error} /> : status}
    </div>
  );
}
