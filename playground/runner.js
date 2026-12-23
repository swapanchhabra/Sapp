// Runs `sapp` on one program. Shared by the worker and the tests.
import { run } from "./wasi.js";

/** The name the program goes by in messages. */
export const FILE = "ਪ੍ਰੋਗਰਾਮ.sapp";
/** Output beyond this many bytes stops the program. */
const LIMIT = 1_000_000;

class Stop extends Error {
  constructor(reason) {
    super(reason);
    this.reason = reason;
  }
}

/**
 * Runs `source` and returns why it ended: "done", "input" (it asked a
 * question that `answers` does not cover yet), "limit" or "stack".
 *
 * A page cannot pause a program to wait for typing, so the page collects one
 * more answer and runs the program again from the start. `print` therefore
 * receives the same beginning each time; sleeps are skipped until the program
 * is past the last answer.
 */
export function runProgram(module, source, answers, print) {
  const encoder = new TextEncoder();
  const decoders = { 1: new TextDecoder(), 2: new TextDecoder() };
  const files = new Map([[FILE, encoder.encode(source)]]);
  let used = 0;
  let size = 0;
  const options = {
    args: ["sapp", "run", FILE],
    files,
    stdin() {
      if (used === answers.length) throw new Stop("input");
      const line = `${answers[used++]}\n`;
      print("in", line);
      return encoder.encode(line);
    },
    output(fd, data) {
      print(fd === 1 ? "out" : "err", decoders[fd].decode(data, { stream: true }));
      size += data.length;
      if (size > LIMIT) throw new Stop("limit");
    },
    sleep(ms) {
      if (used < answers.length) return;
      print("flush", "");
      const end = performance.now() + ms;
      while (performance.now() < end);
    },
  };
  try {
    return { reason: "done", code: run(module, options) };
  } catch (e) {
    if (e instanceof Stop) return { reason: e.reason };
    if (e instanceof RangeError) return { reason: "stack" };
    throw e;
  }
}

/** Formats `source` with `sapp fmt`; the result has `text` or `error`. */
export function formatProgram(module, source) {
  const files = new Map([[FILE, new TextEncoder().encode(source)]]);
  const decoder = new TextDecoder();
  let error = "";
  const code = run(module, {
    args: ["sapp", "fmt", FILE],
    files,
    stdin: () => new Uint8Array(),
    output: (fd, data) => {
      if (fd === 2) error += decoder.decode(data, { stream: true });
    },
    sleep() {},
  });
  return code === 0 ? { text: decoder.decode(files.get(FILE)) } : { error };
}
