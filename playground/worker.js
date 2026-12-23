// Runs programs away from the page, so that an endless loop cannot freeze it.
// The page stops a program by terminating this worker.
import { formatProgram, runProgram } from "./runner.js";

const loading = WebAssembly.compileStreaming(fetch("./sapp.wasm")).catch(async () => {
  // Some servers send .wasm with the wrong content type.
  const response = await fetch("./sapp.wasm");
  if (!response.ok) throw new Error(`sapp.wasm: ${response.status}`);
  return WebAssembly.compile(await response.arrayBuffer());
});
loading.then(
  () => postMessage({ type: "ready" }),
  (e) => postMessage({ type: "failed", message: String(e) }),
);

onmessage = async ({ data }) => {
  let module;
  try {
    module = await loading;
  } catch {
    return; // already reported
  }
  if (data.type === "format") {
    postMessage({ type: "formatted", ...formatProgram(module, data.source) });
    return;
  }
  // Send output in batches: a message per line would swamp the page.
  let batch = [];
  let sent = performance.now();
  const flush = () => {
    if (batch.length) postMessage({ type: "output", pieces: batch });
    batch = [];
    sent = performance.now();
  };
  try {
    const result = runProgram(module, data.source, data.answers, (kind, text) => {
      if (text) batch.push([kind, text]);
      if (kind === "flush" || performance.now() - sent > 50) flush();
    });
    flush();
    postMessage({ type: "end", ...result });
  } catch (e) {
    flush();
    postMessage({ type: "end", reason: "crash", message: String(e) });
  }
};
