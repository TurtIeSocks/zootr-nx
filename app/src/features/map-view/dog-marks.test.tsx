import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import type { HintPin } from "@/bindings";
import { DogMarks } from "@/features/map-view/dog-marks";
import { state } from "@/features/map-view/fixture";
import { useItems } from "@/stores/items";

const pin: HintPin = {
  name: "Mochi",
  map: "FakeField_Child",
  area: "FakeField",
  at: [10, 0, 20],
  floor: null,
  room: null,
};

const found = (area: string | null) =>
  useItems.setState({
    dogs: {
      Mochi: {
        name: "Mochi",
        coat: "#102030",
        face: "#e0d0c0",
        soul: null,
        found: area,
      },
    },
  });

afterEach(() => {
  cleanup();
  useItems.setState({ dogs: {} });
});

test("a dog gets its pin once it's found", () => {
  found(null);
  render(
    <svg>
      <title>Fake map</title>
      <DogMarks
        state={state({ dogs: [pin] })}
        level={{ area: "FakeField", age: 0, floor: null }}
        r={1}
      />
    </svg>,
  );
  expect(screen.queryByText(/Mochi/)).toBeNull();

  act(() => found("Lake Hylia"));
  expect(screen.getByText("Mochi, found in Lake Hylia")).toBeTruthy();
});
