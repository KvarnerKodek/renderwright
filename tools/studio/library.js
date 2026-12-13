import { graph } from "./graph.mjs";
const $ = (s) => document.querySelector(s);
const el = (tag, text) => {
  const node = document.createElement(tag);
  node.textContent = text;
  return node;
};
const button = (text, action) => {
  const b = el("button", text);
  b.onclick = action;
  return b;
};
const data = await fetch("catalog.json").then((r) => r.json());
const { nodes, related } = graph(data.items);
const aliases = new Map(Object.entries(data.aliases || {}));
const areas = data.areas || { Library: Object.keys(data.sections || {}) };
const levels = Object.values(areas).flat();
const dialog = $("dialog"),
  search = $("main input"),
  trail = [];
let level,
  group,
  area,
  changes = false,
  local,
  returnHash;
document.title = data.title;
$("header strong").textContent = data.brand;
$("#editor").href = data.editor;
if (data.publishing) {
  $("#workflow").hidden = false;
  $("#workflow").href = data.publishing;
}
function nav(id, options, current, action) {
  $(id).replaceChildren(
    ...options.map((name) => {
      const b = button(name, () => action(name));
      b.setAttribute("aria-pressed", current === name);
      return b;
    }),
  );
}
function choose(next, filter = "All") {
  level = next;
  area =
    Object.keys(areas).find((key) => areas[key].includes(level)) ||
    Object.keys(areas)[0];
  group = filter;
  search.value = "";
  changes = false;
  history.pushState(
    null,
    "",
    "#" + encodeURIComponent(group === "All" ? level || "" : group),
  );
  render();
}
function route() {
  let key;
  try {
    key = decodeURIComponent(location.hash.slice(1));
  } catch {
    key = "";
  }
  key = aliases.get(key) || key;
  const entry = key.startsWith("item/") ? nodes.get(key.slice(5)) : null;
  const match =
    levels.includes(key) || Object.hasOwn(areas, key)
      ? null
      : data.items.find((x) => x.group === key);
  level =
    entry?.section ||
    match?.section ||
    (levels.includes(key) ? key : null) ||
    (Object.hasOwn(areas, key) ? areas[key][0] : null) ||
    data.home ||
    levels[0];
  area =
    Object.keys(areas).find((k) => areas[k].includes(level)) ||
    Object.keys(areas)[0];
  group = match?.group || "All";
  search.value = "";
  changes = false;
  if (dialog.open) {
    trail.length = 0;
    if (!entry) dialog.close();
  }
  returnHash = entry ? "#" + encodeURIComponent(level || "") : location.hash;
  render();
  if (entry) preview(entry);
}
window.onhashchange = route;
function render() {
  const q = search.value.trim().toLowerCase();
  const visible = data.items.filter((x) =>
    changes ? x.changed : !level || level === x.section,
  );
  nav(
    "#areas",
    Object.keys(areas).length > 1 ? Object.keys(areas) : [],
    changes ? "" : area,
    (key) => choose(areas[key][0]),
  );
  nav("#levels", areas[area], changes ? "" : level, (name) => choose(name));
  $("h1").textContent = changes ? "Changed designs" : level || data.title;
  $("#description").textContent = changes
    ? "Compare these previews with the last published release."
    : data.sections?.[level] || "";
  const groups = [...new Set(visible.map((x) => x.group))];
  nav("#groups", groups.length > 1 ? ["All", ...groups] : [], group, (name) =>
    choose(level, name),
  );
  if (changes) $("#groups").replaceChildren();
  $("#changes").textContent = changes ? "Show library" : "Show changes";
  const items = visible.filter(
    (x) =>
      (group === "All" || x.group === group) &&
      [x.title, x.group, x.detail].join(" ").toLowerCase().includes(q),
  );
  $("output").textContent = items.length
    ? items.length + (items.length === 1 ? " design" : " designs")
    : "No matches";
  $("#grid").replaceChildren(
    ...items.map((x) => {
      const card = button("", () => preview(x)),
        img = el("img", "");
      img.alt = "";
      img.loading = "lazy";
      img.src = x.cover || x.pages[0];
      const count = related(x.id, "usedBy", true).length;
      const label = el("small", x.group);
      label.append(
        el(
          "em",
          x.changed
            ? "Changed"
            : count
              ? count + " linked"
              : x.views
                ? x.views.length + " views"
                : x.pages
                  ? x.pages.length + " pages"
                  : "",
        ),
      );
      card.append(img, label, el("b", x.title), el("p", x.detail));
      return card;
    }),
  );
}
search.oninput = render;
const images = (x) => x.pages || [x.cover];
function clearFile() {
  if (local) URL.revokeObjectURL(local);
  local = null;
  $("#file").value = "";
}
function clean() {
  $("#live")?.remove();
  $("#image").hidden = false;
  clearFile();
}
dialog.onclose = () => {
  clean();
  trail.length = 0;
  if (location.hash.startsWith("#item/"))
    history.replaceState(
      null,
      "",
      returnHash || location.pathname + location.search,
    );
};
$("#close").onclick = () => dialog.close();
function preview(item, start = item.startPage ?? 0) {
  clean();
  if (!dialog.open && !location.hash.startsWith("#item/"))
    returnHash = location.hash;
  history.replaceState(null, "", "#item/" + encodeURIComponent(item.id));
  const list = images(item);
  let page = start;
  const follow = (x) => {
    trail.push([item, page]);
    preview(x);
  };
  $("#back").hidden = !trail.length;
  $("#back").onclick = () => preview(...trail.pop());
  $("#context").textContent = [item.section, item.group]
    .filter(Boolean)
    .join(" / ");
  $("aside h2").textContent = item.title;
  $("#detail").textContent = item.detail;
  $("#source").hidden = !item.source;
  $("#source").href = item.source || "";
  $("#variants").replaceChildren();
  const url = new URL(item.href, location.href);
  for (const [name, values] of [
    ["theme", item.themes],
    ["device", item.devices],
    ["variant", item.variants],
    ["state", item.states],
  ]) {
    if (!values?.length) continue;
    const label = el("label", name[0].toUpperCase() + name.slice(1)),
      select = el("select", "");
    const optional = name === "variant" || name === "state";
    if (optional) select.add(new Option("Default", ""));
    for (const v of values) select.add(new Option(v, v));
    select.value = url.searchParams.get(name) || (optional ? "" : values[0]);
    select.onchange = () => {
      url.searchParams.set(name, select.value);
      $("#original").href = url.href;
      const src = new URL(url);
      src.searchParams.set("preview", "1");
      const frame = document.createElement("iframe");
      frame.id = "live";
      frame.title = item.title + " interactive preview";
      frame.src = src.href;
      $("#live")?.remove();
      $("#image").hidden = true;
      $("figure").append(frame);
    };
    label.append(select);
    $("#variants").append(label);
  }
  $("#related").replaceChildren();
  for (const other of data.items) {
    const parent = other.id === item.parent;
    if (!parent && other.parent !== item.id) continue;
    const ref = parent ? item.reference : other.reference;
    const title = parent
      ? ref
        ? "Reference · "
        : "Based on · "
      : ref
        ? "References this · "
        : "Uses this · ";
    $("#related").append(button(title + other.title, () => follow(other)));
  }
  function links() {
    for (const [id, title, dir] of [
      ["#dependencies", "Dependencies", "uses"],
      ["#used", "Used by", "usedBy"],
    ]) {
      const matches = related(item.id, dir, $("#deep").checked);
      $(id).replaceChildren(el("h3", title + " · " + matches.length));
      for (const x of matches) {
        const b = button(x.title, () => follow(x));
        b.append(el("small", x.section || x.group));
        $(id).append(b);
      }
    }
  }
  $("#deep").onchange = links;
  links();
  const alternative = $("#alternative");
  const others = data.items
    .filter((x) => x.id !== item.id)
    .sort(
      (a, b) =>
        Number(b.section === item.section) - Number(a.section === item.section),
    );
  alternative.replaceChildren();
  if (item.previous) alternative.add(new Option("Last publication", ""));
  for (const x of others)
    alternative.add(
      new Option([x.section, x.title].filter(Boolean).join(" / "), x.id),
    );
  const before = $("#before");
  function compare(active) {
    before.hidden = $("#pair").hidden = !active;
    $("#compare").setAttribute("aria-pressed", active);
    $("figure figcaption").textContent = active ? item.title : "";
    if (!active) return;
    const other = nodes.get(alternative.value);
    const src =
      local ||
      (other
        ? images(other)[
            item.views && other.views
              ? other.views.indexOf(item.views[page])
              : page
          ] ||
          other.cover ||
          images(other)[0]
        : item.previous?.[page]);
    $("#before figcaption").textContent = local
      ? "Local image"
      : other
        ? other.title
        : src
          ? "Last publication"
          : "New page";
    const img = $("#before img");
    img.hidden = !src;
    if (src) img.src = src;
  }
  compare(false);
  $("#compare").onclick = () => compare(before.hidden);
  alternative.onchange = () => {
    clearFile();
    compare(true);
  };
  $("#file").onchange = (e) => {
    const file = e.target.files[0];
    if (!file || !/^image\/(png|jpeg|webp)$/.test(file.type)) return;
    clearFile();
    local = URL.createObjectURL(file);
    compare(true);
  };
  $("#views").replaceChildren(
    ...(item.views || []).map((text, i) => button(text, () => show(i))),
  );
  function show(n) {
    page = Math.min(list.length - 1, Math.max(0, n));
    [...$("#views").children].forEach((b, i) =>
      b.setAttribute("aria-pressed", i === page),
    );
    $("#original").textContent = item.views
      ? "Full size ↗"
      : item.pages
        ? "Open PDF ↗"
        : item.interactive
          ? "Open in editor ↗"
          : "Open ↗";
    $("#original").href = item.views ? list[page] : url.href;
    $("#name").textContent = item.labels?.[page] || item.title;
    $("#image").src = list[page];
    $("#image").alt = item.title + " preview " + (page + 1);
    $("dialog span").textContent = page + 1 + " / " + list.length;
    for (const s of ["#prev", "#next", "dialog span"])
      $(s).hidden = list.length === 1;
    $("#prev").disabled = !page;
    $("#next").disabled = page === list.length - 1;
    if (!before.hidden) compare(true);
  }
  $("#prev").onclick = () => show(page - 1);
  $("#next").onclick = () => show(page + 1);
  dialog.onkeydown = (e) => {
    if (e.target.matches("input,select")) return;
    if (e.key === "ArrowLeft") show(page - 1);
    if (e.key === "ArrowRight") show(page + 1);
  };
  show(start);
  if (!dialog.open) dialog.showModal();
  dialog.scrollTop = $("aside").scrollTop = 0;
}
if (data.review) {
  $("#release").hidden = false;
  $("#summary").textContent = data.review;
  if (data.removed?.length)
    $("#summary").append(el("p", "Removed · " + data.removed.join(", ")));
  const publish = $("#publish");
  publish.hidden = false;
  publish.onclick = async () => {
    if (!confirm("Publish this entire reviewed release?")) return;
    publish.disabled = true;
    publish.textContent = "Publishing…";
    try {
      const response = await fetch("publish", {
        method: "POST",
        headers: { "X-Studio-Action": "publish" },
      });
      if (response.status !== 204) throw Error();
      publish.textContent = "Published";
    } catch {
      publish.textContent = "Check publisher log";
    }
  };
  $("#changes").onclick = () => {
    changes = !changes;
    group = "All";
    search.value = "";
    render();
  };
}
route();
