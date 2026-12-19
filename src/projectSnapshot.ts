/** Copy changed branches of a JSON-like document and reuse unchanged, detached values. */
export function shareSnapshot<T>(current: T, previous?: T): T {
  if (Object.is(current, previous)) return current;
  if (current === null || typeof current !== 'object') return current;
  if (Array.isArray(current)) {
    const old = Array.isArray(previous) ? previous : [];
    const items = current.map((item, index) => shareSnapshot(item, old[index]));
    return (old.length === items.length && items.every((item, i) => Object.is(item, old[i]))
      ? old : items) as T;
  }
  const record = current as Record<string, unknown>;
  const old = previous && typeof previous === 'object' && !Array.isArray(previous)
    ? previous as Record<string, unknown> : undefined;
  const keys = Object.keys(record);
  let unchanged = !!old && Object.keys(old).length === keys.length;
  const entries = keys.map(key => {
    const value = shareSnapshot(record[key], old?.[key]);
    if (unchanged && (!Object.hasOwn(old!, key) || !Object.is(value, old![key]))) unchanged = false;
    return [key, value] as const;
  });
  return unchanged ? previous! : Object.fromEntries(entries) as T;
}
