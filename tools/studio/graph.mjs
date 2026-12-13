export function graph(items) {
  const nodes = new Map(),
    reverse = new Map(),
    forward = new Map();
  for (const [i, item] of items.entries()) {
    item.id ??= "entry-" + i;
    if (typeof item.id !== "string" || !item.id || nodes.has(item.id))
      throw Error("Invalid or duplicate design ID " + item.id);
    nodes.set(item.id, item);
    reverse.set(item.id, new Set());
  }
  for (const item of items) {
    const deps = new Set(item.dependencies || []);
    if (item.parent && !item.reference) deps.add(item.parent);
    for (const id of deps) {
      if (!nodes.has(id)) throw Error(item.id + " requires missing " + id);
      reverse.get(id).add(item.id);
    }
    if (item.parent && !nodes.has(item.parent))
      throw Error("Unknown parent " + item.parent);
    forward.set(item.id, deps);
  }
  const done = new Set(),
    path = new Set();
  function visit(id) {
    if (path.has(id)) throw Error("Dependency cycle at " + id);
    if (done.has(id)) return;
    path.add(id);
    forward.get(id).forEach(visit);
    path.delete(id);
    done.add(id);
  }
  nodes.forEach((_, id) => visit(id));
  function related(id, direction, deep = false) {
    const edges = direction === "uses" ? forward : reverse;
    const ids = new Set(edges.get(id));
    if (deep)
      for (const next of ids) edges.get(next).forEach((x) => ids.add(x));
    return Array.from(ids, (key) => nodes.get(key));
  }
  return { nodes, related };
}
