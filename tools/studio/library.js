const $ = (s) => document.querySelector(s);
const data = await fetch("catalog.json").then((r) => r.json());
document.title = data.title;
$("strong").textContent = data.brand;
$("h1").textContent = data.title;
$("#editor").href = data.editor;
const levels = Object.keys(data.sections || {});
const hash = location.hash.slice(1);
let group = data.items.find((x) => encodeURI(x.group) === hash)?.group || "All";
let level =
  levels.find((x) => encodeURI(x) === hash) ||
  data.items.find((x) => x.group === group)?.section ||
  data.home ||
  levels[0];
function filterBar(selector, values, current, select) {
  $(selector).replaceChildren(
    ...values.map((name) => {
      const b = document.createElement("button");
      b.textContent = name;
      b.setAttribute("aria-pressed", current === name);
      b.onclick = () => {
        select(name);
        history.replaceState(
          null,
          "",
          "#" + encodeURI(group === "All" ? level || "" : group),
        );
        render();
      };
      return b;
    }),
  );
}
const dialog = $("dialog");
$("#close").onclick = () => dialog.close();
function preview(item) {
  if (!item.pages) {
    location.assign(item.href);
    return;
  }
  let page = 0;
  dialog.classList.toggle("responsive", !!item.views);
  $("#views").replaceChildren();
  for (const [index, title] of (item.views || []).entries()) {
    const button = document.createElement("button");
    button.textContent = title;
    button.onclick = () => show(index);
    $("#views").append(button);
  }
  $("#related").replaceChildren();
  for (const other of data.items) {
    if (!other.id || !item.id) continue;
    const parent = other.id === item.parent;
    if (!parent && other.parent !== item.id) continue;
    const link = document.createElement("button");
    link.textContent = (parent ? "Based on · " : "Uses this · ") + other.title;
    link.onclick = () => preview(other);
    $("#related").append(link);
  }
  $("#original").href = item.href;
  $("#source").hidden = !item.source;
  $("#source").href = item.source || "";
  function show(n) {
    page = Math.min(item.pages.length - 1, Math.max(0, n));
    for (const [index, button] of [...$("#views").children].entries())
      button.setAttribute("aria-pressed", index === page);
    $("#original").textContent = item.views ? "Full size ↗" : "Open PDF ↗";
    $("#original").href = item.views ? item.pages[page] : item.href;
    $("#name").textContent = item.labels?.[page] || item.title;
    $("dialog img").src = item.pages[page];
    $("dialog img").alt = item.title + " page " + (page + 1);
    $("dialog span").textContent = page + 1 + " / " + item.pages.length;
    $("#prev").disabled = !page;
    $("#next").disabled = page === item.pages.length - 1;
  }
  $("#prev").onclick = () => show(page - 1);
  $("#next").onclick = () => show(page + 1);
  dialog.onkeydown = (e) => {
    if (e.key === "ArrowLeft") show(page - 1);
    if (e.key === "ArrowRight") show(page + 1);
  };
  show(item.startPage ?? 0);
  if (!dialog.open) dialog.showModal();
}
function render() {
  const q = $("input").value.trim().toLowerCase();
  const visible = data.items.filter((x) => !level || level === x.section);
  filterBar("#levels", levels, level, (name) => {
    level = name;
    group = "All";
    $("input").value = "";
  });
  $("#description").textContent = data.sections?.[level] || "";
  filterBar(
    "#groups",
    ["All", ...new Set(visible.map((x) => x.group))],
    group,
    (name) => (group = name),
  );
  const items = visible.filter(
    (x) =>
      (group === "All" || x.group === group) &&
      [x.title, x.group, x.detail].join(" ").toLowerCase().includes(q),
  );
  $("output").textContent = items.length
    ? items.length + " designs"
    : "No matches";
  $("#grid").replaceChildren(
    ...items.map((x) => {
      const a = document.createElement(x.pages ? "button" : "a");
      if (x.pages) a.onclick = () => preview(x);
      else a.href = x.href;
      const img = document.createElement("img");
      img.src = x.cover || x.pages[0];
      img.alt = "";
      img.loading = "lazy";
      const title = document.createElement("b");
      title.textContent = x.title;
      const detail = document.createElement("small");
      const base = data.items.find((y) => y.id && y.id === x.parent);
      detail.textContent = x.group + "   /   " + x.detail;
      if (base) detail.textContent += " · " + base.title;
      a.append(img, detail, title);
      return a;
    }),
  );
}
$("input").oninput = render;
render();
