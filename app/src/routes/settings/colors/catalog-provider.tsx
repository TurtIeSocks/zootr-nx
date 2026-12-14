import { type PropsWithChildren, useEffect, useState } from "react";
import { message } from "@/lib/api";
import { palettes as kept, readPalettes, usePaletteKey } from "@/lib/catalogs";
import { CatalogContext } from "@/routes/settings/colors/catalog-context";

/** Reads every palette, and why the catalog couldn't be, for the parts
 * under it. Subscribes to what the read is keyed on. */
export function CatalogProvider({ children }: PropsWithChildren) {
  const key = usePaletteKey();

  const [palettes, setPalettes] = useState(() => kept.get(key));
  const [error, setError] = useState<string>();

  useEffect(() => {
    const read = kept.get(key);
    setPalettes(read);
    if (read) return;
    let live = true;
    readPalettes(key)
      .then((p) => live && setPalettes(p))
      .catch((e) => live && setError(message(e)));
    return () => {
      live = false;
    };
  }, [key]);

  return (
    <CatalogContext
      value={{ palettes: palettes ?? [], loading: !palettes && !error, error }}
    >
      {children}
    </CatalogContext>
  );
}
