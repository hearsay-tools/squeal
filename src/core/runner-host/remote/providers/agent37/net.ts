import { isIP, connect as netConnect, type Socket } from "node:net";
import { type TLSSocket, connect as tlsConnect } from "node:tls";
import {
  cancelling,
  connectThrough,
  LocalError,
  safeReason,
  stopped,
  trustedContext,
} from "../proxy.js";

/*
 * Spec 026 D7.3.1, D7.3.2 (rows 026-15, 026-100): how Squeal reaches
 * Agent37, its API and its SSH tunnel. The proxy choice, `CONNECT` and the
 * trusted certificates are the providers' shared transport (`../proxy.ts`);
 * this file keeps what is Agent37's: the API key, with its placeholder on
 * a proxied connection, and opening an endpoint over the resolved proxy.
 */

/** Where a connection goes: a host and port, over TLS or not. */
export interface Endpoint {
  readonly host: string;
  readonly port: number;
  readonly tls: boolean;
}

/**
 * The API key in `env[keyEnv]`; else a placeholder when a proxy carries
 * the connection (an injecting proxy replaces it on the wire); else throws
 * naming the variable, before any connection is made.
 */
export function apiKeyFor(keyEnv: string, proxied: boolean, env: NodeJS.ProcessEnv): string {
  const key = env[keyEnv];
  if (key !== undefined && key !== "") return key;
  if (proxied) return "placeholder";
  throw new LocalError(
    `no Agent37 API key: set ${keyEnv}, or reach Agent37 through a proxy that adds it ("proxy", "proxyEnv" or HTTPS_PROXY)`,
  );
}

/** Resolves once `socket` is connected (or TLS-secured), rejecting on its first error or at `signal`. */
function ready<T extends Socket>(
  socket: T,
  event: string,
  timeoutMs: number,
  what: string,
  signal: AbortSignal | undefined,
): Promise<T> {
  return new Promise((resolve, reject) => {
    const fail = (error: LocalError) => {
      settle();
      socket.destroy();
      reject(error);
    };
    const timer = setTimeout(() => {
      fail(new LocalError(`${what}: no connection within ${timeoutMs} ms`));
    }, timeoutMs);
    const detach = cancelling(signal, () => fail(stopped(what)));
    const settle = () => {
      clearTimeout(timer);
      detach();
    };
    socket.once("error", (error) => fail(new LocalError(`${what}: ${safeReason(error)}`)));
    socket.once(event, () => {
      settle();
      resolve(socket);
    });
    if (signal?.aborted === true) fail(stopped(what));
  });
}

/** An open connection to `target`, and whether a proxy carries it. */
export interface Opened {
  readonly socket: Socket | TLSSocket;
  readonly proxied: boolean;
}

/**
 * Opens `target`: through `proxy` (the caller's `resolveProxy`, `null` for
 * an `http:` target) when one is given, else directly; TLS is verified
 * against `trustedContext`. ALPN asks for HTTP/1.1.
 * `signal` ends the opening wherever it stands (review 0.1.659-r2 B1):
 * the proxy's `CONNECT`, the connection or the TLS handshake.
 */
export async function openEndpoint(
  target: Endpoint,
  proxy: URL | null,
  env: NodeJS.ProcessEnv,
  timeoutMs: number,
  signal?: AbortSignal,
): Promise<Opened> {
  const what = `${target.host}:${target.port}`;
  if (signal?.aborted === true) throw stopped(what);
  if (!target.tls) {
    const socket = netConnect({ host: target.host, port: target.port });
    return { socket: await ready(socket, "connect", timeoutMs, what, signal), proxied: false };
  }
  const tunnel =
    proxy === null ? undefined : await connectThrough(proxy, target, env, timeoutMs, signal);
  const secure = tlsConnect({
    ...(tunnel === undefined ? { host: target.host, port: target.port } : { socket: tunnel }),
    // SNI names a host, never an address.
    ...(isIP(target.host) === 0 ? { servername: target.host } : {}),
    secureContext: trustedContext(env),
    ALPNProtocols: ["http/1.1"],
  });
  try {
    return {
      socket: await ready(secure, "secureConnect", timeoutMs, what, signal),
      proxied: proxy !== null,
    };
  } catch (error) {
    tunnel?.destroy();
    throw error;
  }
}
