// The few WASI calls Luau's C++ library (wasi-libc, libc++) makes in the
// web player. There are no files or arguments: output goes to the console.
let memory = null;
export function setMemory(m) { memory = m; }
const view = () => new DataView(memory.buffer);
const bytes = () => new Uint8Array(memory.buffer);
const decoder = new TextDecoder();
const lines = { 1: '', 2: '' };
const ERRNO_BADF = 8, ERRNO_NOSYS = 52;

export function fd_write(fd, iovs, iovsLen, written) {
  let total = 0;
  for (let i = 0; i < iovsLen; i++) {
    const ptr = view().getUint32(iovs + i * 8, true);
    const len = view().getUint32(iovs + i * 8 + 4, true);
    const text = decoder.decode(bytes().subarray(ptr, ptr + len));
    total += len;
    if (fd === 1 || fd === 2) {
      lines[fd] += text;
      let at;
      while ((at = lines[fd].indexOf('\n')) >= 0) {
        (fd === 2 ? console.warn : console.log)('[luau]', lines[fd].slice(0, at));
        lines[fd] = lines[fd].slice(at + 1);
      }
    }
  }
  view().setUint32(written, total, true);
  return 0;
}
export function clock_time_get(id, precision, out) {
  const ns = id === 0 ? BigInt(Date.now()) * 1000000n : BigInt(Math.round(performance.now() * 1e6));
  view().setBigUint64(out, ns, true);
  return 0;
}
export function clock_res_get(id, out) { view().setBigUint64(out, 1000n, true); return 0; }
export function random_get(ptr, len) { crypto.getRandomValues(bytes().subarray(ptr, ptr + len)); return 0; }
export function environ_sizes_get(count, size) { view().setUint32(count, 0, true); view().setUint32(size, 0, true); return 0; }
export function environ_get() { return 0; }
export function args_sizes_get(count, size) { view().setUint32(count, 0, true); view().setUint32(size, 0, true); return 0; }
export function args_get() { return 0; }
export function proc_exit(code) { throw new Error('the game exited with code ' + code); }
export function sched_yield() { return 0; }
export function fd_close() { return 0; }
export function fd_seek() { return ERRNO_BADF; }
export function fd_read() { return ERRNO_BADF; }
export function fd_fdstat_get(fd, out) { if (fd > 2) return ERRNO_BADF; view().setUint8(out, 2); return 0; }
export function fd_fdstat_set_flags() { return ERRNO_NOSYS; }
export function fd_prestat_get() { return ERRNO_BADF; }
export function fd_prestat_dir_name() { return ERRNO_BADF; }
export function fd_filestat_get() { return ERRNO_BADF; }
export function path_open() { return ERRNO_NOSYS; }
export function path_filestat_get() { return ERRNO_NOSYS; }
export function path_unlink_file() { return ERRNO_NOSYS; }
export function path_remove_directory() { return ERRNO_NOSYS; }
export function path_create_directory() { return ERRNO_NOSYS; }
export function path_rename() { return ERRNO_NOSYS; }
export function poll_oneoff() { return ERRNO_NOSYS; }
