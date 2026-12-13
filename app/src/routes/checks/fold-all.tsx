import { ChevronsDownUp, ChevronsUpDown } from "lucide-react";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { setFolds } from "@/routes/checks/folds";
import { sectionsNow } from "@/routes/checks/sections";

/** Expand all and Collapse all, over every section the list shows. */
export function FoldAll() {
  return (
    <span className="flex">
      <Tip tip="Expand all">
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label="Expand all"
          onClick={() => setFolds(sectionsNow(), false)}
        >
          <ChevronsUpDown />
        </Button>
      </Tip>
      <Tip tip="Collapse all">
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label="Collapse all"
          onClick={() => setFolds(sectionsNow(), true)}
        >
          <ChevronsDownUp />
        </Button>
      </Tip>
    </span>
  );
}
