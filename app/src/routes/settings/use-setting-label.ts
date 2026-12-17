import { useConfig } from "@/stores/config";

/** The label of the setting `word` names, from the schema. A choice's pick,
 * `id=pick`, reads as both labels: `Frogs: All Seven`. */
export const useSettingLabel = () => {
  const schema = useConfig((s) => s.schema);

  return (word: string) => {
    const [id, value] = word.split("=");
    const def = schema.find((d) => d.id === id);
    if (!def) return word;
    const options = def.kind.type === "choice" ? def.kind.options : [];
    const pick = options.find((o) => o.id === value);
    return pick ? `${def.label}: ${pick.label}` : def.label;
  };
};
