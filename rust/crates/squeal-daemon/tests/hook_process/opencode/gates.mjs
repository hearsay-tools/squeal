import { subscribe, unsubscribe } from "node:diagnostics_channel";

// Gate only the real client's socket. No replacement endpoint, manufactured
// response, access to the client object or re-sending a lost operation.
export function connection(n, gate) {
  const watch = ({ socket }) => {
    if (--n !== 0) return;
    unsubscribe("net.client.socket", watch);
    gate(socket);
  };
  subscribe("net.client.socket", watch);
}

// Observe the actual response after the client's greeting exchange. Only
// keep the selected frame locally, never log packets or clone credentials.
export function reply(n = 1) {
  const promise = Promise.withResolvers();
  connection(n, (socket) => {
    let sent = false;
    let bytes = Buffer.alloc(0);
    socket.on("data", (chunk) => {
      if (!sent) {
        sent = socket.bytesWritten > 0;
        return;
      }
      bytes = Buffer.concat([bytes, chunk]);
      if (bytes.length >= 4 && bytes.length === 4 + bytes.readUInt32BE()) {
        promise.resolve(JSON.parse(bytes.subarray(4).toString()));
      }
    });
  });
  return promise.promise;
}

export function heldResponse(n) {
  const blocked = Promise.withResolvers();
  connection(n, (socket) =>
    socket.on("data", () => {
      if (socket.bytesWritten === 0) return;
      socket.pause();
      socket.on("readable", () => blocked.resolve(socket));
    }),
  );
  return blocked.promise;
}
