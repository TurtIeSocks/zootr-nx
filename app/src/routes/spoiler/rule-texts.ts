import { createContext } from "react";

/** Each check's rule in words, by hash, worked out once a spoiler. */
export const RuleTexts = createContext<Map<string, string>>(new Map());
