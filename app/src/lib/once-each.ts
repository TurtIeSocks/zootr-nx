/** `read` made to run once a session for each key: the dump doesn't
 * change under it. A failed read is asked again next time. */
export function onceEach<T>(read: (key: string) => Promise<T>) {
  const held = new Map<string, Promise<T>>();
  return (key: string) => {
    const had = held.get(key);
    if (had) return had;
    const load = read(key);
    held.set(key, load);
    load.catch(() => held.get(key) === load && held.delete(key));
    return load;
  };
}
