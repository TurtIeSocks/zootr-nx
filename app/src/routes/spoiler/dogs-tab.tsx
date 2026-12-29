import { useSpoiler } from "@/routes/spoiler/spoiler-context";

/** Each moved dog and the area it's in. */
export function DogsTab() {
  const { spoiler } = useSpoiler();

  return (
    <ul aria-label="Dogs" className="flex flex-col px-5 py-4">
      {spoiler.dogs.map((d) => (
        <li
          key={d.name}
          className="flex h-8.5 items-center gap-2 px-2 text-[13px]"
        >
          <span className="w-80 text-ink-muted">{d.name}</span>
          <span className="flex-1 font-medium">{d.area}</span>
        </li>
      ))}
    </ul>
  );
}
