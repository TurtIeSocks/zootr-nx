// The base components `useBaseComponent` sends code to. A row says: `base`
// written with these props is `use`, from `from`. Each component exported
// under `src/components/buttons/` has a row (`lint-base.test.ts`).

export const BASES = [
  {
    base: "Button",
    when: { variant: "ghost", size: "icon-xs" },
    use: "GhostIconButton",
    from: "@/components/buttons/ghost",
  },
  {
    base: "Button",
    when: { variant: "ghost", size: "sm" },
    use: "GhostButton",
    from: "@/components/buttons/ghost",
  },
];
