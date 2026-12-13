import { realpathSync } from "node:fs";
import { createServer } from "node:http";
import { realpath, stat } from "node:fs/promises";
import { createReadStream } from "node:fs";
import { extname, join, sep } from "node:path";
import { pathToFileURL } from "node:url";

const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".mjs": "text/javascript",
  ".css": "text/css",
  ".json": "application/json",
  ".pdf": "application/pdf",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".woff2": "font/woff2",
  ".txt": "text/plain",
};

export async function studio(root, { prefix = "/", authorize, publish } = {}) {
  const base = await realpath(root);
  if (!/^\/(?:[a-zA-Z0-9_-]+\/)*$/.test(prefix))
    throw Error("Invalid mount path");
  let busy = false;
  return createServer(async (req, res) => {
    res.setHeader("Cache-Control", "private, no-store");
    res.setHeader("X-Content-Type-Options", "nosniff");
    res.setHeader("Referrer-Policy", "no-referrer");
    const fail = (status) => {
      res.writeHead(status);
      res.end();
    };
    try {
      if (!(await authorize?.(req))) return fail(401);
      if (publish && req.method === "POST" && req.url === prefix + "publish") {
        if (
          req.headers.origin !== "http://127.0.0.1:" + req.socket.localPort ||
          req.headers["x-studio-action"] !== "publish"
        )
          return fail(403);
        if (busy) return fail(409);
        busy = true;
        try {
          await publish();
          res.writeHead(204);
          res.end();
        } catch (error) {
          console.error(error);
          busy = false;
          fail(500);
        }
        return;
      }
      if (!["GET", "HEAD"].includes(req.method)) return fail(405);
      const path = decodeURIComponent(req.url.split("?")[0]);
      if (
        !path.startsWith(prefix) ||
        path.includes("\\") ||
        path.split("/").some((s) => s.startsWith("."))
      )
        return fail(404);
      const name = path.slice(prefix.length) || "index.html";
      const type = types[extname(name)];
      if (!type) return fail(404);
      const file = await realpath(join(base, name));
      if (!file.startsWith(base + sep)) return fail(404);
      const info = await stat(file);
      if (!info.isFile()) return fail(404);
      res.setHeader(
        "Content-Security-Policy",
        type === "image/svg+xml"
          ? "sandbox; default-src 'none'; img-src data:; style-src 'unsafe-inline'"
          : "default-src 'self'; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; frame-src 'self' blob:; frame-ancestors 'self'; base-uri 'none'; form-action 'none'",
      );
      res.writeHead(200, { "Content-Type": type, "Content-Length": info.size });
      if (req.method === "HEAD") return res.end();
      createReadStream(file)
        .on("error", () => res.destroy())
        .pipe(res);
    } catch {
      fail(404);
    }
  });
}
if (
  import.meta.main ??
  (process.argv[1] &&
    pathToFileURL(realpathSync(process.argv[1])).href === import.meta.url)
) {
  const { STUDIO_HEADER, STUDIO_PREFIX: prefix, PORT = 8080 } = process.env;
  if (!STUDIO_HEADER || !/^[a-z0-9-]+$/i.test(STUDIO_HEADER))
    throw Error("Set STUDIO_HEADER to the trusted proxy identity header");
  const header = STUDIO_HEADER.toLowerCase();
  const server = await studio(process.argv[2], {
    prefix,
    authorize: (req) => Boolean(req.headers[header]?.trim()),
  });
  server.listen(Number(PORT), "127.0.0.1");
}
