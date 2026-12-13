const units = ["B", "KB", "MB", "GB"];
const step = 1024;

export function formatBytes(value: number): string {
  let size = value;
  let unit = 0;
  while (size >= step && unit < units.length - 1) {
    size /= step;
    unit += 1;
  }
  const digits = unit === 0 || size >= 100 ? 0 : 1;
  return `${size.toFixed(digits)} ${units[unit]}`;
}

export function formatCount(value: number): string {
  return value.toLocaleString("en-US");
}

export function formatMz(value: number): string {
  return value.toFixed(6);
}

export function formatRt(value: number): string {
  return value.toFixed(5);
}

export function formatSeconds(ms: number): string {
  return `${(ms / 1000).toFixed(3)} s`;
}

const linkPattern = /(?:[a-z][a-z0-9+.-]*:\/\/|\/proxy\/https?\/)[^\s"'<>()]+/gi;

function shortenLink(link: string): string {
  const trailing = /[.,:;!]+$/.exec(link)?.[0] ?? "";
  const withoutTrailing = link.slice(0, link.length - trailing.length);
  const path = withoutTrailing.replace(/^[a-z][a-z0-9+.-]*:\/\/|^\/proxy\/https?\//i, "").split(/[?#]/)[0];
  const parts = path.split("/").filter((part) => part !== "");
  const fileName = parts.length > 1 ? parts[parts.length - 1] : "the server";
  return fileName + trailing;
}

export function hideHosts(text: string): string {
  return text.replace(linkPattern, shortenLink);
}

export function formatPercent(part: number, whole: number): string {
  if (whole <= 0) return "0%";
  const percent = (part / whole) * 100;
  if (percent > 0 && percent < 0.1) return "<0.1%";
  return `${percent.toFixed(percent >= 10 ? 0 : 1)}%`;
}
