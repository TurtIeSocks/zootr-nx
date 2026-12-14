import { fireEvent, screen } from "@testing-library/react";

/** Opens the dropdown labelled `label` and picks its option `name`, as a
 * mouse does: a Radix select opens on a pointer press. */
export function choose(label: string, name: string) {
  fireEvent.pointerDown(screen.getByRole("combobox", { name: label }), {
    button: 0,
    ctrlKey: false,
    pointerType: "mouse",
  });
  fireEvent.click(screen.getByRole("option", { name }));
}
