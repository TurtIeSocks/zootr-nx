import { expect, test } from "vitest";
import {
  matching,
  takeWord,
  wordAt,
} from "@/features/map-view/room-card/rule-words";

const WORDS = [
  { word: "bombs", doc: "" },
  { word: "item:bow", doc: "" },
  { word: "bow", doc: "adult and item:bow" },
  { word: "switch:room-b-cleared", doc: "" },
];

test("the word under the caret runs across a colon and dashes", () => {
  expect(wordAt("bombs or switch:ro", 18)).toEqual({
    start: 9,
    end: 18,
    word: "switch:ro",
  });
  expect(wordAt("bombs or ", 9).word).toBe("");
});

test("taking a word replaces the one under the caret", () => {
  expect(takeWord("bom or bow", 2, "bombs")).toEqual({
    text: "bombs or bow",
    caret: 5,
  });
});

test("the list puts the words a typed piece starts before those holding it", () => {
  expect(matching(WORDS, "bo").map((w) => w.word)).toEqual([
    "bombs",
    "bow",
    "item:bow",
  ]);
  expect(matching(WORDS, "")).toEqual([]);
  expect(matching(WORDS, "bombs")).toEqual([]);
});
