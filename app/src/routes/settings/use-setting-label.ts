import { useConfig } from "@/stores/config";

/** The label of the setting `id`, from the schema. */
export const useSettingLabel = () => {
  const schema = useConfig((s) => s.schema);

  return (id: string) => schema.find((d) => d.id === id)?.label ?? id;
};
