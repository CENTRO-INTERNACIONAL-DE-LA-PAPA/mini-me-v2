import { openUrl } from "@tauri-apps/plugin-opener";

/** `url` when it is a web address the browser may open, otherwise null. */
export function webUrl(url: string | null | undefined): string | null {
  return url && /^https?:\/\//i.test(url.trim()) ? url.trim() : null;
}

/** A browser-openable URL for a DOI, or null when absent. */
export function doiUrl(doi: string | null | undefined): string | null {
  const trimmed = doi?.trim();
  if (!trimmed) return null;
  if (/^https?:\/\//i.test(trimmed)) return webUrl(trimmed);
  const cleaned = trimmed.replace(/^doi:\s*/i, "").trim();
  return cleaned ? webUrl(`https://doi.org/${cleaned}`) : null;
}

/** Opens a web address from `webUrl` in the system's default browser. */
export function openLink(url: string) {
  openUrl(url).catch((e) => console.error("could not open", url, e));
}
