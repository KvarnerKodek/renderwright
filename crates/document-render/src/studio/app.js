"use strict";
const $ = (s) => document.querySelector(s),
  data = JSON.parse($("#data").textContent);
const { themes, components, docs, breakpoints } = data,
  $canvas = $("#canvas"),
  scene = $("#scene");
const style = document.createElement("style");
style.textContent = data.fonts;
document.head.append(style);
const keys = (o) => Object.keys(o || {}),
  nice = (s) => s.replace(/[-_]/g, " ").replace(/^\w/, (c) => c.toUpperCase());
const entry = (parent, tag, text = "", attrs = {}) => {
  const el = document.createElement(tag);
  el.textContent = text;
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  parent.append(el);
  return el;
};
const action = (parent, text, fn) => {
  const b = entry(parent, "button", text);
  b.onclick = fn;
  return b;
};
const options = (el, names, value) => {
  el.replaceChildren();
  for (const n of names)
    entry(el, "option", nice(n || "Default"), { value: n });
  el.value = value;
};
const items = [];
function register(kind, values, group) {
  for (const name of keys(values)) {
    const meta = docs.components?.[name] || {};
    items.push({
      kind,
      name,
      id: kind + "/" + name,
      group: group || meta.group || "Components",
      meta,
    });
  }
}
register("screen", data.fragments, "Screens");
register("model", docs.models, "3D studies");
register("component", components);
register("token", themes[keys(themes)[0]], "Tokens");
register("asset", data.assets, "Assets");
let selected =
  items.find((i) => i.id === location.hash.slice(1)) ||
  items.find((i) => i.kind === "screen" && i.name === docs.home) ||
  items[0];
let zoom = 0,
  compare = false,
  variant = "",
  state = "",
  pending = [],
  historyStack = [];
const query = new URLSearchParams(location.search);
const embedded = query.get("preview") === "1";
document.body.classList.toggle("embedded", embedded);
const storageKey = "rw-studio:" + location.pathname + ":" + data.name;
try {
  if (!embedded) pending = JSON.parse(localStorage.getItem(storageKey) || "[]");
} catch {}
function persist() {
  if (embedded) return;
  try {
    localStorage.setItem(storageKey, JSON.stringify(pending));
  } catch {}
}
function save(change) {
  historyStack.push(pending);
  pending = pending.filter((p) => p.id !== change.id).concat(change);
  persist();
  render();
}
function byId(id) {
  return pending.find((p) => p.id === id);
}
function choose(item) {
  if (!item) return;
  selected = item;
  history.replaceState(null, "", "#" + item.id);
  state = variant = "";
  zoom = 0;
  $("nav").classList.remove("open");
  $("#canvas").scrollTo(0, 0);
  tree();
  inspector();
  render();
}
$("#project").textContent = data.name;
document.title = nice(data.name) + " · Renderwright";
options($("#theme"), keys(themes), keys(themes)[0]);
options(
  $("#device"),
  keys(breakpoints),
  keys(breakpoints).find((k) => breakpoints[k].fluid) || keys(breakpoints)[0],
);
for (const name of ["theme", "device"]) {
  const select = $("#" + name);
  if ([...select.options].some((o) => o.value === query.get(name)))
    select.value = query.get(name);
}
const mode = () => $("#theme").value;
function tree() {
  const parent = $("#tree"),
    q = $("#search").value.toLowerCase();
  const old = new Map(
    [...parent.children].map((d) => [d.dataset.name, d.open]),
  );
  parent.replaceChildren();
  const groups = Map.groupBy(
    items.filter((i) =>
      (i.group + " " + nice(i.name) + " " + i.name).toLowerCase().includes(q),
    ),
    (i) => i.group,
  );
  for (const [name, list] of groups) {
    const d = entry(parent, "details", "", { "data-name": name });
    d.open =
      !!q || name === selected?.group || (old.get(name) ?? name === "Screens");
    entry(entry(d, "summary", name), "span", list.length);
    for (const item of list) {
      const b = action(d, nice(item.name.replace(/^assets\//, "")), () =>
        choose(item),
      );
      b.setAttribute("aria-current", item === selected);
    }
  }
  if (!groups.size) entry(parent, "small", "No matches");
}
function source(theme, path) {
  return path.split(".").reduce((o, k) => o?.[k], data.sources[theme])?.$value;
}
function resolve(theme, path, seen = new Set()) {
  if (seen.has(path)) return;
  seen.add(path);
  const v = byId(theme + ":" + path)?.value ?? source(theme, path);
  if (typeof v === "string" && /^\{.+\}$/.test(v))
    return resolve(theme, v.slice(1, -1), seen);
  return v ?? themes[theme][path]?.value;
}
function tokenEditor(parent, path) {
  const theme = mode(),
    t = themes[theme][path];
  if (!t) return;
  const raw = source(theme, path),
    v = resolve(theme, path);
  entry(parent, "h3", path);
  if (typeof raw === "string" && raw.startsWith("{"))
    action(parent, "↳ " + raw, () =>
      choose(items.find((i) => i.id === "token/" + raw.slice(1, -1))),
    );
  if (
    (t.type === "color" && /^#[a-f\d]{6}$/i.test(v)) ||
    (t.type === "dimension" && v.unit !== "css")
  ) {
    const color = t.type === "color";
    const field = entry(
      entry(parent, "label", color ? v.toUpperCase() : "Dimension · " + v.unit),
      "input",
      "",
      { type: color ? "color" : "number", step: "any" },
    );
    field.value = color ? v : v.value;
    field.onchange = () => {
      if (!field.value || !field.checkValidity()) return;
      save({
        id: theme + ":" + path,
        theme,
        path,
        value: color ? field.value : { ...v, value: Number(field.value) },
      });
      inspector();
    };
  } else entry(parent, "pre", JSON.stringify(t.value, null, 2));
}
function inspectNode(node) {
  const detail = $("#details");
  detail.replaceChildren();
  const name = node.dataset.rwComponent;
  if (name) {
    entry(detail, "h3", "Anatomy");
    action(detail, nice(name), () =>
      choose(items.find((i) => i.id === "component/" + name)),
    );
    const box = node.getBoundingClientRect();
    entry(
      detail,
      "small",
      Math.round(box.width) + " × " + Math.round(box.height) + " px",
    );
    for (const [k, v] of Object.entries(
      JSON.parse(node.dataset.rwTokens || "{}"),
    )) {
      const row = entry(detail, "div", "", { class: "pair" });
      entry(row, "span", k);
      action(row, v, () => choose(items.find((i) => i.id === "token/" + v)));
    }
    for (const [label, prop, group] of [
      ["Padding", "padding", "space"],
      ["Corner radius", "border-radius", "radius"],
      ["Gap", "gap", "space"],
    ]) {
      const list = keys(themes[mode()]).filter((k) =>
        k.startsWith(group + "."),
      );
      if (!list.length) continue;
      const field = entry(entry(detail, "label", label), "select");
      const id = selected.id + ":layout:" + node.dataset.preview + ":" + prop;
      options(field, ["", ...list], byId(id)?.token || "");
      field.onchange = () =>
        save({
          id,
          owner: selected.id,
          index: node.dataset.preview,
          property: prop,
          token: field.value,
        });
    }
    if (!node.children.length && node.textContent.trim()) {
      const text = entry(entry(detail, "label", "Preview copy"), "input");
      text.value = node.textContent;
      text.onchange = () =>
        save({
          id: selected.id + ":copy:" + node.dataset.preview,
          owner: selected.id,
          index: node.dataset.preview,
          text: text.value,
        });
    }
  }
}
function inspector() {
  $("#details").replaceChildren();
  const parent = $("#controls");
  parent.replaceChildren();
  const { kind, name, meta, id } = selected,
    c = components[name];
  entry(parent, "h3", nice(kind));
  entry(parent, "strong", nice(name));
  if (meta.use) entry(parent, "p", meta.use);
  if (kind === "component") {
    for (const [key, map, value] of [
      ["Variant", c.variants, variant],
      ["State", c.states, state],
    ]) {
      if (!keys(map).length) continue;
      const select = entry(entry(parent, "label", key), "select", "", {
        "aria-label": key,
      });
      options(select, ["", ...keys(map)], value);
      select.onchange = () => {
        if (key === "State") state = select.value;
        else variant = select.value;
        render();
      };
    }
    entry(parent, "h3", "Implementation");
    entry(parent, "pre", JSON.stringify(c, null, 2));
    if (meta.avoid) entry(parent, "p", "Avoid " + meta.avoid);
    if (meta.accessibility) entry(parent, "p", meta.accessibility);
    if (meta.related)
      for (const other of meta.related)
        action(parent, nice(other), () =>
          choose(items.find((i) => i.id === "component/" + other)),
        );
  }
  if (kind === "model") modelControls(parent);
  if (kind === "token") tokenEditor(parent, name);
  if (kind === "asset") {
    const a = data.assets[name];
    entry(parent, "p", a.type);
    action(parent, "Download asset ↓", () =>
      download(
        name.split("/").pop(),
        Uint8Array.from(atob(a.base64), (c) => c.charCodeAt(0)),
        a.type,
      ),
    );
    if (a.type === "image/svg+xml") {
      action(parent, "Export current SVG ↓", () =>
        download(
          name.split("/").pop(),
          bodyFor(selected).replace(
            /var\(--rw-([\\.\w-]+)\)/g,
            (m, k) => resolve(mode(), k.replaceAll("\\", "")) ?? m,
          ),
          a.type,
        ),
      );
      const path = bodyFor(selected).match(/ d="([^"]+)"/)?.[1];
      if (path) {
        const edit = entry(
          entry(parent, "label", "First vector path"),
          "textarea",
        );
        edit.value = path;
        edit.onchange = () => {
          if (/^[MmZzLlHhVvCcSsQqTtAaEe\d.,+\s-]+$/.test(edit.value))
            save({ id: id + ":path", d: edit.value });
          else edit.value = path;
        };
      }
    }
  }
  if (kind === "screen") {
    entry(parent, "p", data.screens[name].title);
    entry(parent, "small", "Select a layer to inspect its size and tokens.");
    entry(parent, "h3", "Theme");
    for (const key of [
      "color.paper",
      "color.ink",
      "color.action",
      "color.muted",
    ]) {
      const v = resolve(mode(), key);
      if (!v) continue;
      const row = entry(parent, "div", "", { class: "pair" });
      const swatch = entry(row, "span");
      swatch.style.cssText =
        "width:18px;height:18px;border:1px solid #dfe6ed;border-radius:4px";
      swatch.style.backgroundColor = v;
      entry(row, "span", nice(key.split(".")[1]));
      action(row, v, () => tokenEditor($("#details"), key));
    }
  }
  $("#note").value = byId(id + ":note")?.comment || "";
  $("#status").textContent = pending.length + " local edits";
}
function bodyFor(item) {
  const { kind, name } = item;
  if (kind === "screen") return data.fragments[name];
  if (kind === "component") {
    const sample = data.samples[name];
    switch (data.components[name].primitive) {
      case "row":
        return "<table><tbody>" + sample + "</tbody></table>";
      case "cell":
        return "<table><tbody><tr>" + sample + "</tr></tbody></table>";
      default:
        return sample;
    }
  }
  if (kind === "asset") {
    const a = data.assets[name];
    if (a.type === "image/svg+xml") {
      const raw = new TextDecoder().decode(
        Uint8Array.from(atob(a.base64), (c) => c.charCodeAt(0)),
      );
      const edit = byId(item.id + ":path");
      return edit ? raw.replace(/ d="[^"]+"/, ' d="' + edit.d + '"') : raw;
    }
    return /^image\/(png|jpeg|gif|webp)$/.test(a.type)
      ? '<img alt="" src="data:' + a.type + ";base64," + a.base64 + '">'
      : "Download to inspect";
  }
  return "";
}
const frameStyle =
  "body{min-width:0}body.sample{padding:32px;display:grid;place-items:center;min-height:100vh}body.sample>*{max-width:100%}body.sample>svg{width:90%;max-height:72vh}body.sample>article,body.sample>figure,body.sample>div{width:100%} [data-rw-component]:hover{outline:1px dashed #23aec3;outline-offset:3px} :focus-visible{outline:3px solid currentColor;outline-offset:4px}@media(prefers-reduced-motion:reduce){*{transition:none!important}}";
function render() {
  scene.replaceChildren();
  const { kind, name } = selected,
    device = breakpoints[$("#device").value];
  const screen = kind === "screen",
    paper = screen && data.screens[name].pages > 1;
  const dims = paper
    ? Object.values(breakpoints).find((b) => b.paper) || device
    : device;
  const w = screen ? dims.width : Math.min(dims.width, 600),
    h = paper
      ? dims.height * data.screens[name].pages
      : screen
        ? dims.height
        : 390;
  const modes = compare
    ? [mode(), keys(themes).find((k) => k !== mode()) || mode()]
    : [mode()];
  const scale =
    zoom ||
    Math.min(
      1,
      Math.max(
        0.08,
        ($canvas.clientWidth - 64 - 24 * (modes.length - 1)) /
          (modes.length * w),
      ),
      ($canvas.clientHeight - 70) / (paper ? dims.height : h),
    );
  $("#fit").textContent = Math.round(scale * 100) + "%";
  $("#fit").dataset.value = scale;
  $("#name").textContent = nice(name);
  $("#measure").textContent = w + " × " + h + " px";
  for (const theme of modes) {
    const box = entry(scene, "div", "", { class: "frame" });
    box.style.width = w * scale + "px";
    box.style.height = h * scale + "px";
    entry(box, "small", theme);
    if (kind === "model") {
      drawModel(box, docs.models[name], w, h, theme, scale);
      continue;
    }
    const frame = entry(box, "iframe", "", {
      sandbox: "allow-same-origin",
      title: name + " " + theme,
      width: w,
      height: h,
    });
    frame.style.transform = "scale(" + scale + ")";
    frame.onload = () => {
      const doc = frame.contentDocument;
      if (!doc?.body) return;
      doc.body.dataset.rwComponent = data.page || "";
      const root = doc.documentElement;
      for (const [path, t] of Object.entries(themes[theme])) {
        const v = resolve(theme, path);
        if (t.type === "color" && typeof v === "string")
          root.style.setProperty("--rw-" + path, v);
        if (t.type === "dimension" && v && v.unit !== "css")
          root.style.setProperty("--rw-" + path, v.value + v.unit);
      }
      if (kind === "token") {
        const t = themes[theme][name],
          block = entry(doc.body, "div", name);
        const prop = "var(--rw-" + CSS.escape(name) + ")";
        block.style.cssText =
          "font:18px Inter;padding:20px;overflow-wrap:anywhere";
        if (t?.type === "color") {
          const swatch = entry(block, "div");
          swatch.style.cssText =
            "height:180px;border-radius:12px;margin:12px 0;background:" + prop;
          entry(block, "p", resolve(theme, name));
        }
        if (t?.type === "typography") {
          block.style.font = prop;
          block.textContent = "Sample text";
        }
        if (t?.type === "dimension") {
          const ruler = entry(block, "div");
          ruler.style.cssText =
            "height:16px;background:currentColor;margin-top:12px;width:" +
            prop +
            ";max-width:100%";
        }
      }
      if (kind === "component") {
        const element = doc.body.querySelector("[data-rw-component]");
        if (!element) return;
        if (variant) element.dataset.rwVariant = variant;
        if (state) element.dataset.rwState = state;
        if (state === "loading" || state === "disabled")
          element.setAttribute("disabled", "");
      }
      doc.body.querySelectorAll("[data-rw-component]").forEach((el, i) => {
        el.dataset.preview = i;
        for (const change of pending)
          if (
            change.owner === selected.id &&
            change.index === String(i) &&
            change.property &&
            change.token
          )
            el.style.setProperty(
              change.property,
              "var(--rw-" + CSS.escape(change.token) + ")",
            );
        const copy = byId(selected.id + ":copy:" + i);
        if (copy && !el.children.length) el.textContent = copy.text;
      });
      if (
        kind === "component" &&
        doc.body.querySelector("[data-rw-component]") &&
        theme === mode()
      )
        inspectNode(doc.body.querySelector("[data-rw-component]"));
      doc.addEventListener("click", (ev) => {
        if (ev.target.closest("a")) ev.preventDefault();
        const tab = ev.target.closest("[role=tab]");
        if (tab) {
          const tabs = tab.closest("[data-rw-primitive=tabs]");
          const buttons = [...tabs.querySelectorAll("[role=tab]")];
          const panels = tabs.querySelectorAll(":scope>[role=tabpanel]");
          buttons.forEach((b, i) => {
            b.setAttribute("aria-selected", b === tab);
            if (b === tab) b.dataset.rwState = "selected";
            else delete b.dataset.rwState;
            if (panels[i]) panels[i].hidden = b !== tab;
          });
        }
        const node = ev.target.closest("[data-rw-component]");
        if (node) inspectNode(node);
      });
    };
    frame.srcdoc =
      "<!doctype html><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:\"><style>" +
      data.fonts +
      data.styles[theme] +
      data.rules +
      frameStyle +
      '</style><body class="' +
      (screen ? "" : "sample") +
      '">' +
      bodyFor(selected) +
      "</body>";
  }
}
function download(name, value, type) {
  const url = URL.createObjectURL(new Blob([value], { type })),
    a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 2000);
}
$("#saveNote").onclick = () => {
  save({ id: selected.id + ":note", comment: $("#note").value });
  inspector();
};
$("#export").onclick = () =>
  download(
    data.name + ".review.json",
    JSON.stringify(
      { version: 1, project: data.name, changes: pending },
      null,
      2,
    ),
    "application/json",
  );
$("#undo").onclick = () => {
  pending = historyStack.pop() || pending.slice(0, -1);
  persist();
  inspector();
  render();
};
$("#compare").onclick = () => {
  compare = !compare;
  $("#compare").setAttribute("aria-pressed", compare);
  zoom = 0;
  render();
};
$("#theme").onchange = () => {
  inspector();
  render();
};
$("#device").onchange = () => {
  zoom = 0;
  render();
};
$("#library").onclick = () => $("nav").classList.toggle("open");
$("#inspect").onclick = () => $("aside").classList.toggle("open");
$("#search").oninput = tree;
document.addEventListener("keydown", (e) => {
  if (e.key === "/" && !e.target.matches("input,textarea")) {
    e.preventDefault();
    $("nav").classList.add("open");
    $("#search").focus();
  }
});
$("#fit").onclick = () => {
  zoom = 0;
  render();
};
for (const [id, d] of [
  ["plus", 1.25],
  ["minus", 0.8],
])
  $("#" + id).onclick = () => {
    zoom = Math.min(3, Math.max(0.1, Number($("#fit").dataset.value) * d));
    render();
  };
$canvas.onpointerdown = (e) => {
  if (e.button !== 0) return;
  $canvas.setPointerCapture(e.pointerId);
  $canvas.onpointermove = (m) => {
    if ($canvas.hasPointerCapture(e.pointerId))
      $canvas.scrollBy(-m.movementX, -m.movementY);
  };
};
if (selected) {
  choose(selected);
  if (selected.kind === "component") {
    const component = components[selected.name];
    if (keys(component.states).includes(query.get("state")))
      state = query.get("state");
    if (keys(component.variants).includes(query.get("variant")))
      variant = query.get("variant");
    if (state || variant) {
      inspector();
      render();
    }
  }
  new ResizeObserver(render).observe($canvas);
}
