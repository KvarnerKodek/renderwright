import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { posix } from "node:path";

const files = new Set(
  execFileSync("git", ["ls-files", "-z"], { encoding: "utf8" })
    .split("\0")
    .filter(Boolean),
);
const errors = [];
const example =
  /(?:^|\.)(?:example\.(?:com|org|net)|invalid|test|example|localhost)$/i;

for (const file of files) {
  const fail = (message) => errors.push(file + " — " + message);
  if (
    /(?:^|\/)(?:\.env(?:\..*)?|id_(?:rsa|ed25519)|.*\.(?:key|pem|p12|pfx))$/i.test(
      file,
    )
  )
    fail("private file type");
  const data = readFileSync(file);
  if (data.includes(0)) continue;
  const source = data.toString("utf8");
  if (
    /(?:^|[\s"'=(])(?:\/(?:Users|home)\/[^/\s]+\/|[a-z]:\\Users\\)/im.test(
      source,
    )
  )
    fail("personal path");
  if (/-----BEGIN (?:[A-Z]+ )?PRIVATE KEY-----/.test(source))
    fail("private key");
  if (!file.endsWith("-OFL.txt")) {
    for (const [, host] of source.matchAll(/[\w.+-]+@([\w.-]+\.[a-z]{2,})/gi)) {
      if (!example.test(host)) fail("use a reserved email domain");
    }
  }
  if (!file.endsWith(".md")) continue;
  for (const [, link] of source.matchAll(/\]\(([^)\s]+)\)/g)) {
    if (/^(?:https?:|#)/.test(link)) continue;
    const target = posix.join(posix.dirname(file), link.split("#")[0]);
    if (
      !files.has(target) &&
      ![...files].some((name) => name.startsWith(target + "/"))
    )
      fail("missing link " + link);
  }
}
if (errors.length) {
  console.error(errors.join("\n"));
  process.exitCode = 1;
} else console.log("Checked " + files.size + " tracked files");
