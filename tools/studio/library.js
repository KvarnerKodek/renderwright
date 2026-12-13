const $ = (s) => document.querySelector(s);
const data = await fetch("catalog.json").then((r) => r.json());
document.title = data.title;
$("strong").textContent = data.brand;
$("h1").textContent = data.title;
$("#editor").href = data.editor;
const groups = ["All", ...new Set(data.items.map((x) => x.group))];
let group =
  groups.find((name) => encodeURI(name) === location.hash.slice(1)) || "All";
const dialog = $("dialog");
$("#close").onclick = () => dialog.close();
function preview(item) {
  let page = 0;
  $("#original").href = item.href;
  $("#source").hidden = !item.source;
  $("#source").href = item.source || "";
  function show(n) {
    page = Math.min(item.pages.length - 1, Math.max(0, n));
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
  dialog.showModal();
}
function render() {
  const q = $("input").value.trim().toLowerCase();
  const items = data.items.filter(
    (x) =>
      (group === "All" || x.group === group) &&
      [x.title, x.group, x.detail].join(" ").toLowerCase().includes(q),
  );
  $("output").textContent = items.length
    ? items.length + " designs"
    : "No matches";
  for (const b of $("nav").children)
    b.setAttribute("aria-pressed", b.textContent === group);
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
      detail.textContent = x.group + "   /   " + x.detail;
      a.append(img, detail, title);
      return a;
    }),
  );
}
for (const name of groups) {
  const b = document.createElement("button");
  b.textContent = name;
  b.onclick = () => {
    group = name;
    history.replaceState(null, "", "#" + name);
    render();
  };
  $("nav").append(b);
}
$("input").oninput = render;
render();
