import { init, parseIon, parseMzml, type Header, type SampleFile } from "quantion";
import { toFetchable, toProxied } from "./remote";

const cacheSize = 16 * 1024 * 1024;

export async function openIonFile(url: string, headers: Header[] = []): Promise<SampleFile> {
  await init();
  const address = headers.length > 0 ? toProxied(url) : toFetchable(url);
  const target = new URL(address, globalThis.location.origin);
  return parseIon(target, { maxCacheSize: cacheSize, headers });
}

export async function openSampleBytes(
  bytes: ArrayBuffer,
  name: string,
): Promise<SampleFile> {
  await init();
  if (name.toLowerCase().endsWith(".mzml")) return parseMzml(bytes);
  return parseIon(bytes, { maxCacheSize: cacheSize });
}
