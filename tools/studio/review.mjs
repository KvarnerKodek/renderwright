import { realpathSync } from "node:fs";
import { createHash, randomBytes } from "node:crypto";
import { readFile, writeFile, copyFile, mkdir, cp } from "node:fs/promises";
import { resolve, join, extname, sep } from "node:path";
import { pathToFileURL } from "node:url";
import { spawn } from "node:child_process";
import { studio } from "./serve.mjs";
import { graph } from "./graph.mjs";

const read = async (dir) =>
  JSON.parse(await readFile(join(dir, "catalog.json"), "utf8"));
const media = (item) => item.pages || [item.cover];
function path(dir, name) {
  const file = resolve(dir, name);
  if (
    !file.startsWith(resolve(dir) + sep) ||
    !/^\.(jpg|png|svg|webp|jpeg)$/i.test(extname(file))
  )
    throw Error("Invalid preview file");
  return file;
}
async function digest(file) {
  return createHash("sha256")
    .update(await readFile(file))
    .digest("hex");
}
function id(item) {
  if (item.component) return "component-" + item.component;
  if (item.href?.includes("#screen/")) return item.href;
  return item.id || item.href;
}
export async function prepare(candidate, baseline, review) {
  const current = await read(candidate),
    old = await read(baseline);
  const previous = new Map(old.items.map((x) => [id(x), x]));
  graph(current.items);
  await cp(candidate, review, {
    recursive: true,
    errorOnExist: true,
    force: false,
  });
  await mkdir(join(review, "previous"));
  let added = 0,
    changed = 0,
    index = 0;
  for (const item of current.items) {
    const key = id(item);
    const prev = previous.get(key);
    previous.delete(key);
    if (!prev) {
      item.changed = true;
      added++;
      continue;
    }
    const pages = media(item),
      before = media(prev);
    item.previous = [];
    for (const [i, name] of pages.entries()) {
      const prior =
        before[
          item.views && prev.views ? prev.views.indexOf(item.views[i]) : i
        ];
      if (!prior) {
        item.changed = true;
        item.previous.push(null);
        continue;
      }
      const source = path(baseline, prior);
      if ((await digest(source)) === (await digest(path(candidate, name)))) {
        item.previous.push(name);
        continue;
      }
      item.changed = true;
      const file = "previous/" + index++ + extname(source);
      await copyFile(source, join(review, file));
      item.previous.push(file);
    }
    if (
      before.length !== pages.length ||
      item.title !== prev.title ||
      item.detail !== prev.detail
    )
      item.changed = true;
    if (item.changed) changed++;
  }
  current.review =
    added + " new · " + changed + " changed · " + previous.size + " removed";
  current.removed = [...previous.values()].map((x) => x.title);
  await writeFile(join(review, "catalog.json"), JSON.stringify(current));
  return current;
}
export async function reviewServer(root, publish) {
  const prefix = "/" + randomBytes(24).toString("hex") + "/";
  const server = await studio(root, {
    prefix,
    authorize: (req) =>
      req.url.startsWith(prefix) &&
      req.headers.host === "127.0.0.1:" + req.socket.localPort,
    publish,
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  return { server, url: "http://127.0.0.1:" + server.address().port + prefix };
}
if (
  import.meta.main ??
  (process.argv[1] &&
    pathToFileURL(realpathSync(process.argv[1])).href === import.meta.url)
) {
  const [candidate, baseline, review, command, ...args] = process.argv.slice(2);
  if (!command)
    throw Error(
      "Provide candidate, baseline, review directory and publication command",
    );
  const data = await prepare(candidate, baseline, review);
  const { server, url } = await reviewServer(review, async () => {
    await new Promise((ok, fail) => {
      const child = spawn(command, args, { stdio: "inherit" });
      child.on("error", fail);
      child.on("exit", (code) =>
        code === 0 ? ok() : fail(Error("Publisher exited with " + code)),
      );
    });
    setTimeout(() => server.close(), 1000);
  });
  console.log(data.review);
  console.log("Private review link (expires when stopped) " + url);
}
