import type { Header } from "quantion";

export interface SiteHeaders {
  headers: Header[];
  remember: boolean;
}

const headerStore = "ion-beam.requestHeaders";

const sites = new Map<string, SiteHeaders>(readStored());

export function toSite(url: string): string {
  try {
    return new URL(url).origin;
  } catch {
    return "";
  }
}

export function readSiteHeaders(url: string): SiteHeaders | null {
  return sites.get(toSite(url)) ?? null;
}

export function saveSiteHeaders(url: string, headers: Header[], remember: boolean): void {
  const site = toSite(url);
  if (site.length === 0) return;
  const kept = headers.filter((header) => header.name.length > 0 && header.value.length > 0);
  if (kept.length === 0) sites.delete(site);
  else sites.set(site, { headers: kept, remember });
  writeStored();
}

export function forgetSiteHeaders(url: string): void {
  sites.delete(toSite(url));
  writeStored();
}

export function headersFor(url: string): Header[] {
  const headers = sites.get(toSite(url))?.headers ?? [];
  return headers.map((header) => ({ name: header.name, value: toHeaderValue(header.name, header.value) }));
}

export function toHeaderValue(name: string, value: string): string {
  const isAuthorization = name.toLowerCase() === "authorization";
  if (isAuthorization && !/\s/.test(value)) return `Bearer ${value}`;
  return value;
}

function writeStored(): void {
  const remembered: Record<string, Header[]> = {};
  for (const [site, entry] of sites) {
    if (entry.remember) remembered[site] = entry.headers;
  }
  try {
    if (Object.keys(remembered).length === 0) localStorage.removeItem(headerStore);
    else localStorage.setItem(headerStore, JSON.stringify(remembered));
  } catch {
    return;
  }
}

function readStored(): [string, SiteHeaders][] {
  try {
    const raw = localStorage.getItem(headerStore);
    if (!raw) return [];
    const stored = JSON.parse(raw) as Record<string, unknown>;
    if (typeof stored !== "object" || stored === null || Array.isArray(stored)) return [];
    const entries: [string, SiteHeaders][] = [];
    for (const [site, list] of Object.entries(stored)) {
      if (!Array.isArray(list)) continue;
      const headers = list.filter(
        (header): header is Header => typeof header?.name === "string" && typeof header?.value === "string",
      );
      if (headers.length > 0) entries.push([site, { headers, remember: true }]);
    }
    return entries;
  } catch {
    return [];
  }
}
