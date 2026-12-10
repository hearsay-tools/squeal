import { spawn } from "node:child_process";
import { createServer, type IncomingMessage } from "node:http";
import type { AddressInfo } from "node:net";

/*
 * Spec 018 D13 as amended 2026-12-10 (row 018-87): a smart HTTP remote that
 * answers only requests carrying one Authorization header, as GitHub does
 * for a token. It serves every bare repository under `projectRoot` through
 * `git http-backend`, with pushes allowed.
 */

export interface HttpRemote {
  /** The base URL, `http://127.0.0.1:<port>/`; a repository is `<url><name>`. */
  readonly url: string;
  readonly close: () => Promise<void>;
}

export async function httpRemote(projectRoot: string, authorization: string): Promise<HttpRemote> {
  const server = createServer((req, res) => {
    void body(req).then(async (input) => {
      if (scheme(req.headers.authorization) !== scheme(authorization)) {
        res.writeHead(401, { "WWW-Authenticate": 'Basic realm="squeal-test"' });
        res.end();
        return;
      }
      const url = new URL(req.url ?? "/", "http://127.0.0.1");
      const output = await backend(input, {
        GIT_PROJECT_ROOT: projectRoot,
        GIT_HTTP_EXPORT_ALL: "1",
        REQUEST_METHOD: req.method ?? "GET",
        PATH_INFO: decodeURIComponent(url.pathname),
        QUERY_STRING: url.search.slice(1),
        CONTENT_TYPE: req.headers["content-type"] ?? "",
        CONTENT_LENGTH: String(input.length),
        HTTP_CONTENT_ENCODING: req.headers["content-encoding"] ?? "",
        GIT_PROTOCOL: String(req.headers["git-protocol"] ?? ""),
        REMOTE_USER: "ci",
        REMOTE_ADDR: "127.0.0.1",
      });
      const split = output.indexOf("\r\n\r\n");
      const head = output.subarray(0, split).toString("utf8");
      let status = 200;
      const headers: Record<string, string> = {};
      for (const line of head.split("\r\n")) {
        const at = line.indexOf(":");
        const name = line.slice(0, at);
        const value = line.slice(at + 1).trim();
        if (name.toLowerCase() === "status") status = Number.parseInt(value, 10);
        else if (name !== "") headers[name] = value;
      }
      res.writeHead(status, headers);
      res.end(output.subarray(split + 4));
    });
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  return {
    url: `http://127.0.0.1:${port}/`,
    close: () => new Promise((resolve) => server.close(() => resolve())),
  };
}

function body(req: IncomingMessage): Promise<Buffer> {
  return new Promise((resolve) => {
    const chunks: Buffer[] = [];
    req.on("data", (chunk: Buffer) => chunks.push(chunk));
    req.on("end", () => resolve(Buffer.concat(chunks)));
  });
}

function backend(input: Buffer, cgi: Record<string, string>): Promise<Buffer> {
  return new Promise((resolve) => {
    const child = spawn("git", ["http-backend"], { env: { ...process.env, ...cgi } });
    const out: Buffer[] = [];
    child.stdout.on("data", (chunk: Buffer) => out.push(chunk));
    child.stderr.resume();
    child.on("close", () => resolve(Buffer.concat(out)));
    child.stdin.on("error", () => {});
    child.stdin.end(input);
  });
}

/** An Authorization header with its scheme, which HTTP compares without case, in lower case. */
function scheme(header: string | undefined): string | undefined {
  const at = header?.indexOf(" ") ?? -1;
  return header === undefined || at < 0
    ? header
    : `${header.slice(0, at).toLowerCase()}${header.slice(at)}`;
}
