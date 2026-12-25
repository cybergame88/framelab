import { strict as assert } from "node:assert";
import { connect } from "node:net";
import { sleep } from "./app.mjs";

export const cmd = (s) => Buffer.concat([Buffer.from("7E0130303030", "hex"), Buffer.from(s, "latin1"), Buffer.from(";\x03", "latin1")]);
export const ok = (s) => Buffer.concat([Buffer.from("020130303030", "hex"), Buffer.from(s, "latin1"), Buffer.from("\x06;\x03", "latin1")]);

export async function client(port) {
  const socket = connect(port, "127.0.0.1");
  await new Promise((r, e) => socket.once("connect", r).once("error", e));
  socket.on("error", () => {});
  let got = Buffer.alloc(0);
  let closed = false;
  socket.on("data", (d) => (got = Buffer.concat([got, d]))).on("close", () => (closed = true));
  return {
    socket,
    closed: () => closed,
    send: (b) => socket.write(b),
    take: async (n, ms = 2000) => {
      for (let t = 0; got.length < n && t < ms; t += 5) await sleep(5);
      const out = got;
      got = Buffer.alloc(0);
      return out;
    },
  };
}
export async function expectReply(c, request, want, label) {
  c.send(request);
  const got = await c.take(want.length);
  assert.equal(got.toString("latin1"), want.toString("latin1"), label);
}
/** Chờ tới khi điều kiện đúng. */
export async function until(f, what, ms = 4000) {
  for (let t = 0; t < ms; t += 50) { if (await f()) return; await sleep(50); }
  assert.fail(`chờ mãi không thấy: ${what}`);
}
