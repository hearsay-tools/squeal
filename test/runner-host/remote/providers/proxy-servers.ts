import { type AddressInfo, connect, createServer as createNetServer, type Socket } from "node:net";
import { createSecureContext, createServer as createTlsServer } from "node:tls";
import { onTestFinished } from "vitest";

/*
 * Row 026-100: a local `CONNECT` proxy for the shared transport's tests,
 * so no test reaches a real proxy. It records each `CONNECT` target and
 * its `Proxy-Authorization`, maps target host names to loopback (so a
 * leaf naming `pve2` can be reached by name), listens over plain TCP or
 * TLS (an `https:` proxy), and can refuse with a raw answer or never
 * answer at all. Closed at the end of the test that made it.
 */

export interface ConnectSeen {
  readonly target: string;
  readonly authorization: string | undefined;
}

export interface MockProxyOptions {
  /** Listen over TLS with this key and certificate: an `https:` proxy. */
  readonly tls?: { readonly key: string; readonly cert: string };
  /** With `tls`: serve the certificate only to a client that names `localhost` in SNI. */
  readonly sniOnly?: boolean;
  /** A target host name mapped to the address the proxy dials; `localhost` is 127.0.0.1. */
  readonly hosts?: Readonly<Record<string, string>>;
  /** `"never"`: read the `CONNECT` and stay silent; a string: write it and close. Unset: tunnel. */
  readonly answer?: "never" | string;
}

export interface MockProxy {
  readonly port: number;
  readonly seen: ConnectSeen[];
  /** The proxy's URL, with `userinfo` (already encoded) when given. */
  url(userinfo?: string): string;
}

function header(head: string, name: string): string | undefined {
  const match = new RegExp(`^${name}: *(.*)$`, "im").exec(head);
  return match?.[1]?.trim();
}

export async function mockProxy(options: MockProxyOptions = {}): Promise<MockProxy> {
  const seen: ConnectSeen[] = [];
  const sockets = new Set<Socket>();
  const hosts: Readonly<Record<string, string>> = { localhost: "127.0.0.1", ...options.hosts };
  const accept = (client: Socket) => {
    sockets.add(client);
    client.on("error", () => {});
    let buffered = Buffer.alloc(0);
    const read = (chunk: Buffer) => {
      buffered = Buffer.concat([buffered, chunk]);
      const end = buffered.indexOf("\r\n\r\n");
      if (end < 0) return;
      client.removeListener("data", read);
      const head = buffered.subarray(0, end).toString("latin1");
      const rest = buffered.subarray(end + 4);
      const target = /^CONNECT (\S+) HTTP\/1\.[01]/.exec(head)?.[1] ?? "";
      seen.push({ target, authorization: header(head, "proxy-authorization") });
      if (options.answer === "never") return;
      if (options.answer !== undefined) {
        client.end(options.answer);
        return;
      }
      const at = target.lastIndexOf(":");
      const name = target.slice(0, at).replace(/^\[|\]$/g, "");
      const upstream = connect(Number(target.slice(at + 1)), hosts[name] ?? name, () => {
        client.write("HTTP/1.1 200 Connection Established\r\n\r\n");
        if (rest.length > 0) upstream.write(rest);
        upstream.pipe(client);
        client.pipe(upstream);
      });
      sockets.add(upstream);
      upstream.on("error", () => client.destroy());
      client.on("close", () => upstream.destroy());
    };
    client.on("data", read);
  };
  const server =
    options.tls === undefined
      ? createNetServer(accept)
      : createTlsServer(
          options.sniOnly === true
            ? {
                SNICallback: (name, done) => {
                  if (name !== "localhost") done(new Error("no certificate for this name"));
                  else
                    done(
                      null,
                      createSecureContext({ key: options.tls?.key, cert: options.tls?.cert }),
                    );
                },
              }
            : { key: options.tls.key, cert: options.tls.cert },
          accept,
        );
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  onTestFinished(() => {
    for (const socket of sockets) socket.destroy();
    return new Promise<void>((done) => server.close(() => done()));
  });
  const port = (server.address() as AddressInfo).port;
  const scheme = options.tls === undefined ? "http" : "https";
  return {
    port,
    seen,
    url: (userinfo) =>
      `${scheme}://${userinfo === undefined ? "" : `${userinfo}@`}${options.tls === undefined ? "127.0.0.1" : "localhost"}:${port}`,
  };
}

/** The error `call` rejected with, checked to carry none of `secrets` anywhere a log could print. */
export async function refusal(call: Promise<unknown>, secrets: readonly string[]): Promise<Error> {
  const error = await call.then(
    () => {
      throw new Error("the call succeeded");
    },
    (caught: unknown) => caught as Error,
  );
  const printed = [error.message, String(error), error.stack ?? "", JSON.stringify(error)];
  for (const [i, secret] of secrets.entries()) {
    // Names the secret by its place only: the test's own output stays clean too.
    if (printed.some((text) => text.includes(secret)))
      throw new Error(`an error carries secret #${i}`);
  }
  return error;
}
