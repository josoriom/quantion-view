import { isSampleFile, readBasename } from "./uploads";
import type { ZipEntry } from "./zipReader";

export interface ZipContents {
  samples: ZipEntry[];
}

function allowEntry(entry: ZipEntry): boolean {
  if (entry.name.startsWith("__MACOSX/")) return false;
  if (entry.name.endsWith("/")) return false;
  return !readBasename(entry.name).startsWith(".");
}

export function findContents(entries: ZipEntry[]): ZipContents {
  const samples = entries.filter((entry) => allowEntry(entry) && isSampleFile(entry.name));
  return { samples: samples.sort((left, right) => left.name.localeCompare(right.name)) };
}
