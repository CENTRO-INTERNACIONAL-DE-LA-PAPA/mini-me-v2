import type { AssetVersion, Author, MiniMe, Uuid } from "../../protocol/types";

export const MAX_VERSION_NAME_CHARS = 60;

type VersionItem =
  | { kind: "single"; version: AssetVersion }
  | { kind: "group"; id: Uuid; versions: AssetVersion[] };

export function versionLabel(number: number): string {
  return number === 1 ? "Original" : `Version ${number}`;
}

function authorName(author: Author | null, miniMes: MiniMe[]): string {
  if (!author) return "";
  if (author.kind === "user") return "You";
  if (author.kind === "mini_me") {
    return miniMes.find((m) => m.id === author.id)?.name ?? "Mini-Me";
  }
  return "Mini-Me";
}

export function versionReasonText(version: AssetVersion, miniMes: MiniMe[]): string {
  const by = authorName(version.author, miniMes);
  let phrase: string;
  switch (version.reason) {
    case "added":
      phrase = by ? `added by ${by}` : "added";
      break;
    case "saved":
      phrase = by ? `saved by ${by}` : "saved";
      break;
    case "replaced":
      phrase = by ? `replaced by ${by}` : "replaced";
      break;
    case "changed_outside":
      phrase = "changed outside Mini-Me";
      break;
    case "restored":
      phrase =
        version.restored_from !== null
          ? `restored from Version ${version.restored_from}`
          : "restored";
      break;
  }
  if (version.name) return `${versionLabel(version.number)}, ${phrase}`;
  return phrase[0].toUpperCase() + phrase.slice(1);
}

function canFold(version: AssetVersion): boolean {
  return version.number !== 1 && !version.current && !version.name;
}

function sameAuthor(a: Author | null, b: Author | null): boolean {
  if (a === null || b === null) return a === b;
  return a.kind === b.kind && a.id === b.id;
}

function sameRun(a: AssetVersion, b: AssetVersion): boolean {
  return a.reason === b.reason && a.deleted === b.deleted && sameAuthor(a.author, b.author);
}

/** Folds runs of two or more neighbouring unnamed versions sharing reason, author and deleted
 * state; Original, current and named versions stay single rows. */
export function groupVersions(versions: AssetVersion[]): VersionItem[] {
  const items: VersionItem[] = [];
  let run: AssetVersion[] = [];

  const flush = () => {
    if (run.length === 1) {
      items.push({ kind: "single", version: run[0] });
    } else if (run.length > 1) {
      items.push({ kind: "group", id: run[0].id, versions: run });
    }
    run = [];
  };

  for (const version of versions) {
    if (!canFold(version)) {
      flush();
      items.push({ kind: "single", version });
      continue;
    }
    if (run.length > 0 && !sameRun(run[0], version)) {
      flush();
    }
    run.push(version);
  }
  flush();
  return items;
}

export function groupReasonText(versions: AssetVersion[], miniMes: MiniMe[]): string {
  const first = versions[0];
  const mixedTargets = versions.some((v) => v.restored_from !== first.restored_from);
  if (first.reason === "restored" && mixedTargets) {
    return "Restored";
  }
  return versionReasonText(first, miniMes);
}
