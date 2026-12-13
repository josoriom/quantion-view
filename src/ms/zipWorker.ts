import { findContents } from "./zipContents";
import type { ZipWorkerScope } from "./zipMessages";
import { listEntries, readEntry } from "./zipReader";

const worker = self as unknown as ZipWorkerScope;

function readError(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}

function sendSample(path: string, bytes: Uint8Array): void {
  worker.postMessage({ type: "sample", path, bytes }, [bytes.buffer]);
}

async function readZip(zip: Blob): Promise<void> {
  const contents = findContents(await listEntries(zip));
  worker.postMessage({
    type: "found",
    total: contents.samples.length,
  });

  for (const entry of contents.samples) {
    worker.postMessage({ type: "started", path: entry.name });
    try {
      sendSample(entry.name, await readEntry(zip, entry));
    } catch (error: unknown) {
      worker.postMessage({ type: "skipped", path: entry.name, message: readError(error) });
    }
  }

  worker.postMessage({ type: "done" });
}

worker.addEventListener("message", (event) => {
  readZip(event.data.zip).catch((error: unknown) => {
    worker.postMessage({ type: "failed", message: readError(error) });
  });
});
