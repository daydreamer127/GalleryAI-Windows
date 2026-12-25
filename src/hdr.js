export function hdrTask(op, ...args) {
  const worker = new Worker("/runtime/hdr.js", { type: "module" });
  return new Promise((resolve, reject) => {
    worker.onmessage = ({ data }) =>
      data.error ? reject(Error(data.error)) : resolve(data.value);
    worker.onerror = (e) => reject(Error(e.message));
    worker.postMessage({ op, args }, args);
  }).finally(() => worker.terminate());
}
