// A small WASI host: just enough of the interface for sapp.wasm to read its
// arguments, use an in-memory folder of files, read input and write output.

const OK = 0;
const BADF = 8;
const INVAL = 28;
const NOENT = 44;
const NOSYS = 52;
const ROOT = 3;
const [CREATE, EXCLUSIVE, TRUNCATE] = [1, 4, 8];
const APPEND = 1;

/** Thrown through the program to end it. */
export class Exit extends Error {
  constructor(code) {
    super(`exit ${code}`);
    this.code = code;
  }
}

/**
 * Runs a compiled module and returns its exit code.
 *   args   command line, starting with the program name
 *   files  Map of path → Uint8Array; the program's changes are written back
 *   stdin  () => Uint8Array, called for more input; may throw to stop the program
 *   output (fd, Uint8Array) for stdout (1) and stderr (2); may throw too
 *   sleep  (milliseconds)
 */
export function run(module, { args, files, stdin, output, sleep }) {
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();
  const argv = args.map((a) => encoder.encode(`${a}\0`));
  const open = new Map();
  let nextFd = ROOT + 1;
  let pending = new Uint8Array();
  let memory;
  const view = () => new DataView(memory.buffer);
  const bytes = (ptr, len) => new Uint8Array(memory.buffer, ptr, len);
  const path = (ptr, len) =>
    decoder.decode(bytes(ptr, len)).normalize("NFC").replace(/^(\.?\/)+/, "");

  /** Calls `f` with each buffer of a scatter/gather list until it returns less than asked. */
  const each = (iovs, count, result, f) => {
    let total = 0;
    for (let i = 0; i < count; i++) {
      const ptr = view().getUint32(iovs + 8 * i, true);
      const len = view().getUint32(iovs + 8 * i + 4, true);
      const n = f(bytes(ptr, len));
      total += n;
      if (n < len) break;
    }
    view().setUint32(result, total, true);
    return OK;
  };
  const write = (file, data) => {
    const at = file.append ? files.get(file.path).length : file.at;
    const old = files.get(file.path);
    const next = new Uint8Array(Math.max(old.length, at + data.length));
    next.set(old);
    next.set(data, at);
    files.set(file.path, next);
    file.at = at + data.length;
    return data.length;
  };
  const stat = (ptr, type, size) => {
    bytes(ptr, 64).fill(0);
    view().setUint8(ptr + 16, type);
    view().setBigUint64(ptr + 32, BigInt(size), true);
    return OK;
  };

  const wasi = {
    args_sizes_get(count, size) {
      view().setUint32(count, argv.length, true);
      view().setUint32(size, argv.reduce((n, a) => n + a.length, 0), true);
      return OK;
    },
    args_get(ptrs, buffer) {
      argv.forEach((a, i) => {
        view().setUint32(ptrs + 4 * i, buffer, true);
        bytes(buffer, a.length).set(a);
        buffer += a.length;
      });
      return OK;
    },
    environ_sizes_get(count, size) {
      view().setUint32(count, 0, true);
      view().setUint32(size, 0, true);
      return OK;
    },
    environ_get: () => OK,
    clock_time_get(_id, _precision, result) {
      view().setBigUint64(result, BigInt(Date.now()) * 1000000n, true);
      return OK;
    },
    random_get(ptr, len) {
      crypto.getRandomValues(bytes(ptr, len));
      return OK;
    },
    proc_exit(code) {
      throw new Exit(code);
    },
    // Only sleeping is supported: one relative clock subscription.
    poll_oneoff(subscriptions, events, count, result) {
      if (count !== 1 || view().getUint8(subscriptions + 8) !== 0) return NOSYS;
      sleep(Number(view().getBigUint64(subscriptions + 24, true)) / 1e6);
      bytes(events, 32).fill(0);
      bytes(events, 8).set(bytes(subscriptions, 8));
      view().setUint32(result, 1, true);
      return OK;
    },
    fd_prestat_get(fd, result) {
      if (fd !== ROOT) return BADF;
      view().setUint32(result, 0, true);
      view().setUint32(result + 4, 1, true);
      return OK;
    },
    fd_prestat_dir_name(fd, ptr) {
      if (fd !== ROOT) return BADF;
      bytes(ptr, 1).set(encoder.encode("/"));
      return OK;
    },
    fd_fdstat_get(fd, result) {
      if (fd > ROOT && !open.has(fd)) return BADF;
      bytes(result, 24).fill(0);
      view().setUint8(result, fd < ROOT ? 2 : fd === ROOT ? 3 : 4);
      view().setBigUint64(result + 8, 0xffffffffffffffffn, true);
      view().setBigUint64(result + 16, 0xffffffffffffffffn, true);
      return OK;
    },
    fd_filestat_get(fd, result) {
      if (fd < ROOT) return stat(result, 2, 0);
      if (fd === ROOT) return stat(result, 3, 0);
      const file = open.get(fd);
      return file ? stat(result, 4, files.get(file.path).length) : BADF;
    },
    path_filestat_get(_fd, _flags, ptr, len, result) {
      const name = path(ptr, len);
      if (name === "" || name === ".") return stat(result, 3, 0);
      return files.has(name) ? stat(result, 4, files.get(name).length) : NOENT;
    },
    path_readlink(_fd, ptr, len) {
      return files.has(path(ptr, len)) ? INVAL : NOENT;
    },
    path_open(_fd, _lookup, ptr, len, flags, _rights, _inherited, mode, result) {
      const name = path(ptr, len);
      if (!files.has(name)) {
        if (!(flags & CREATE) || name === "" || name.includes("/")) return NOENT;
        files.set(name, new Uint8Array());
      } else if (flags & EXCLUSIVE) return 20;
      else if (flags & TRUNCATE) files.set(name, new Uint8Array());
      open.set(nextFd, { path: name, at: 0, append: (mode & APPEND) !== 0 });
      view().setUint32(result, nextFd++, true);
      return OK;
    },
    fd_close: (fd) => (open.delete(fd) || fd <= ROOT ? OK : BADF),
    fd_seek(fd, offset, whence, result) {
      const file = open.get(fd);
      if (!file) return BADF;
      const at = [0, file.at, files.get(file.path).length][whence] + Number(offset);
      if (at < 0) return INVAL;
      file.at = at;
      view().setBigUint64(result, BigInt(at), true);
      return OK;
    },
    fd_read(fd, iovs, count, result) {
      if (fd === 0) {
        if (pending.length === 0) pending = stdin();
        return each(iovs, count, result, (buffer) => {
          const n = Math.min(buffer.length, pending.length);
          buffer.set(pending.subarray(0, n));
          pending = pending.subarray(n);
          return n;
        });
      }
      const file = open.get(fd);
      if (!file) return BADF;
      return each(iovs, count, result, (buffer) => {
        const part = files.get(file.path).subarray(file.at, file.at + buffer.length);
        buffer.set(part);
        file.at += part.length;
        return part.length;
      });
    },
    fd_write(fd, iovs, count, result) {
      const file = open.get(fd);
      if (fd !== 1 && fd !== 2 && !file) return BADF;
      return each(iovs, count, result, (data) => {
        if (file) return write(file, data);
        output(fd, data.slice());
        return data.length;
      });
    },
  };
  // Anything else this module imports but does not need here.
  for (const { name } of WebAssembly.Module.imports(module)) wasi[name] ??= () => NOSYS;

  const instance = new WebAssembly.Instance(module, { wasi_snapshot_preview1: wasi });
  memory = instance.exports.memory;
  try {
    instance.exports._start();
    return 0;
  } catch (e) {
    if (e instanceof Exit) return e.code;
    throw e;
  }
}
