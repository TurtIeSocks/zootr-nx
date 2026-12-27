import { useEditKeys } from "@/features/map-view/use-edit-keys";

/** The map editor's undo and redo keys, with nothing drawn. */
export function EditKeys() {
  useEditKeys(true);

  return null;
}
