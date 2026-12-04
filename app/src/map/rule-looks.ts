import type { Rule } from "@/bindings";

/** Each rule source's name and pin colour in dev mode, legend order. The
 * colours are the app's own tokens, read in both themes. */
export const RULE_LOOKS: Record<Rule, { label: string; className: string }> = {
  guess: { label: "Derived, a guess", className: "text-gold" },
  derived: { label: "Derived", className: "text-info-ink" },
  yours: { label: "Yours", className: "text-primary" },
  hand: { label: "Hand rule", className: "text-medal-shadow" },
  impossible: { label: "Impossible", className: "text-danger" },
  none: { label: "No rule", className: "text-ink-faint" },
};

/** The rule sources in the legend's order. */
export const RULE_ORDER = Object.keys(RULE_LOOKS) as Rule[];

/** The rule source of check `hash`: none when no rule names it. */
export const ruleOf = (rules: Record<string, Rule>, hash: string): Rule =>
  rules[hash] ?? "none";
