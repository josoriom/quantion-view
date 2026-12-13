import { invoke } from "@tauri-apps/api/core";
import type { Point } from "./eic";
import { headersFor } from "./requestHeaders";
import type { ScanQuery } from "quantion";
import type { FeatureMatches, ScanData, ScanFilter } from "./workerMessages";

export interface OpenSample {
  source: string;
  name: string;
  kind: string;
  bytes: number;
  openMs: number;
  eics: number;
  lastEicMs: number;
}

function toFloats(bytes: ArrayBuffer): Float64Array {
  return new Float64Array(bytes);
}

export async function openFile(url: string, _name: string): Promise<void> {
  await invoke("open_sample", { url, headers: headersFor(url) ?? [] });
}

export async function readEic(
  url: string,
  mz: number,
  range: { from: number; to: number },
  ppm: number,
  mzTol: number,
): Promise<Point[]> {
  const window = { mz, from: range.from, to: range.to, ppm, mzTol };
  const values = toFloats(await invoke<ArrayBuffer>("read_eic", { url, window }));
  const half = values.length / 2;
  const points: Point[] = new Array(half);
  for (let i = 0; i < half; i += 1) points[i] = { x: values[i], y: values[half + i] };
  return points;
}

function decodeScans(values: Float64Array): ScanData[] {
  const count = values[0] ?? 0;
  const scans: ScanData[] = [];
  let at = 1;
  for (let i = 0; i < count; i += 1) {
    const rt = values[at];
    const precursor = values[at + 1];
    const n = values[at + 2];
    at += 3;
    const mz = values.slice(at, at + n);
    const intensity = values.slice(at + n, at + 2 * n);
    at += 2 * n;
    scans.push({ rt, precursorMz: Number.isNaN(precursor) ? null : precursor, mz, intensity });
  }
  return scans;
}

export async function readScans(
  url: string,
  query: ScanQuery,
  level: number,
  filter: ScanFilter,
): Promise<ScanData[]> {
  const bytes = await invoke<ArrayBuffer>("read_scans", { url, query, level, filter });
  return decodeScans(toFloats(bytes));
}

interface MatchesIn {
  query: { rt: number; precursorMz: number | null; mz: number[]; intensity: number[] } | null;
  matches: Array<{
    label: string;
    id: string;
    database: string;
    score: number;
    cosine: number;
    formula: string;
    smiles: string;
    mz: number[];
    intensity: number[];
  }>;
}

export async function annotateFeature(
  url: string,
  mz: number,
  rt: number,
  sources: { library: string; model: string; matches: number },
): Promise<FeatureMatches> {
  const found = await invoke<MatchesIn>("annotate_feature", { url, mz, rt, ...sources });
  return {
    query: found.query && {
      ...found.query,
      mz: new Float64Array(found.query.mz),
      intensity: new Float64Array(found.query.intensity),
    },
    matches: found.matches.map((match) => ({
      ...match,
      mz: new Float64Array(match.mz),
      intensity: new Float64Array(match.intensity),
    })),
  };
}

export function closeFile(url: string): void {
  void invoke("close_sample", { url });
}

export function listOpen(): Promise<OpenSample[]> {
  return invoke<OpenSample[]>("list_open");
}
