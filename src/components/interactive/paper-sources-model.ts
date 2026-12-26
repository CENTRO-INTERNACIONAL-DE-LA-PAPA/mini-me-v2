/** A paper in `paper-sources` version 1 preview, `{ papers }`, as *Find Papers* builds it. */
export interface PaperV1 {
  title: string;
  authors?: string[];
  year?: number | null;
  venue?: string | null;
  url?: string | null;
  reason?: string | null;
}

/** One Paper Finder criterion judgement on a paper (`relevance` is 0..3). */
export interface CriterionJudgement {
  name: string;
  relevance: number;
}

/** A paper in `paper-sources` version 2 preview, `{ criteria, papers }`. */
export interface PaperV2 extends PaperV1 {
  relevance?: number | null;
  relevance_score?: number | null;
  criteria?: CriterionJudgement[];
}

export interface PaperSourcesV2Data {
  criteria?: string[];
  papers: PaperV2[];
}

export type SortKey = "relevance" | "newest" | "oldest" | "title";
export type MinRelevance = "0" | "1" | "2" | "3";

/** How many sources show before "Show all sources". */
export const SHOWN_SOURCES = 5;

/** Minimum criterion grade (`0..3`) counted as meeting a search criterion. */
export const MET_CRITERION_LEVEL = 2;

// Paper Finder's own cutoffs for mapping a 0..1 relevance score into its 0..3 levels.
const SCORE_NOT_RELEVANT = 0.25;
const SCORE_SOMEWHAT_RELEVANT = 0.67;
const SCORE_HIGHLY_RELEVANT = 0.99;

const RELEVANCE_LABELS: Record<number, string> = {
  3: "Perfectly relevant",
  2: "Highly relevant",
  1: "Somewhat relevant",
  0: "Not relevant",
};

export const SORT_OPTIONS: readonly SortKey[] = ["relevance", "newest", "oldest", "title"];

export const SORT_LABELS: Record<SortKey, string> = {
  relevance: "Sort by relevance",
  newest: "Newest first",
  oldest: "Oldest first",
  title: "Title (A–Z)",
};

export const MIN_RELEVANCE_OPTIONS: readonly MinRelevance[] = ["0", "1", "2", "3"];

export const MIN_RELEVANCE_LABELS: Record<MinRelevance, string> = {
  "0": "All relevance",
  "1": "Somewhat relevant and up",
  "2": "Highly relevant and up",
  "3": "Perfectly relevant only",
};

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

export function byline(paper: PaperV1): string {
  const authors = paper.authors ?? [];
  const names = authors.slice(0, 3).join(", ") + (authors.length > 3 ? " et al." : "");
  const year = paper.year ? ` (${paper.year})` : "";
  return [names, paper.venue].filter(Boolean).join(", ") + year;
}

function scoreToLevel(score: number): number {
  if (score <= SCORE_NOT_RELEVANT) return 0;
  if (score <= SCORE_SOMEWHAT_RELEVANT) return 1;
  if (score <= SCORE_HIGHLY_RELEVANT) return 2;
  return 3;
}

function isUnitScore(score: number): boolean {
  return Number.isFinite(score) && score >= 0 && score <= 1;
}

/** A paper's 0..3 relevance level, falling back to Paper Finder's cutoffs for a 0..1 score. */
function effectiveRelevanceLevel(paper: PaperV2): number | null {
  if (typeof paper.relevance === "number" && paper.relevance in RELEVANCE_LABELS) {
    return paper.relevance;
  }
  if (typeof paper.relevance_score === "number" && isUnitScore(paper.relevance_score)) {
    return scoreToLevel(paper.relevance_score);
  }
  return null;
}

export function hasFilterableRelevance(papers: readonly PaperV2[]): boolean {
  return papers.some((paper) => effectiveRelevanceLevel(paper) !== null);
}

/** What a paper shows for its relevance: the level label, or a formatted score when unjudged. */
export function relevanceDisplay(paper: PaperV2): { label: string; level: number | null } | null {
  if (typeof paper.relevance === "number" && paper.relevance in RELEVANCE_LABELS) {
    return { label: RELEVANCE_LABELS[paper.relevance], level: paper.relevance };
  }
  const score = paper.relevance_score;
  if (typeof score === "number" && Number.isFinite(score)) {
    if (isUnitScore(score)) {
      return {
        label: `Relevance ${Math.round(score * 100)}%`,
        level: scoreToLevel(score),
      };
    }
    return { label: `Relevance ${Number(score.toFixed(2))}`, level: null };
  }
  return null;
}

/** A paper's criterion judgements aligned to the search's criterion order. */
export function orderedCriteria(
  paper: PaperV2,
  searchCriteria: readonly string[],
): CriterionJudgement[] {
  const items = paper.criteria ?? [];
  if (items.length === 0) return [];
  const byName = new Map(items.map((item) => [item.name, item]));
  const ordered: CriterionJudgement[] = [];
  for (const name of searchCriteria) {
    const match = byName.get(name);
    if (match) {
      ordered.push(match);
      byName.delete(name);
    }
  }
  return [...ordered, ...byName.values()];
}

function meetsRequiredCriteria(paper: PaperV2, required: ReadonlySet<string>): boolean {
  if (required.size === 0) return true;
  const met = new Set(
    (paper.criteria ?? [])
      .filter((criterion) => criterion.relevance >= MET_CRITERION_LEVEL)
      .map((criterion) => criterion.name),
  );
  for (const name of required) {
    if (!met.has(name)) return false;
  }
  return true;
}

function compareYears(
  leftYear: number | null | undefined,
  rightYear: number | null | undefined,
  descending: boolean,
): number {
  const leftMissing = leftYear == null;
  const rightMissing = rightYear == null;
  if (leftMissing || rightMissing) return leftMissing === rightMissing ? 0 : leftMissing ? 1 : -1;
  return descending ? rightYear - leftYear : leftYear - rightYear;
}

function compareBySort(left: PaperV2, right: PaperV2, sort: Exclude<SortKey, "relevance">): number {
  if (sort === "newest") return compareYears(left.year, right.year, true);
  if (sort === "oldest") return compareYears(left.year, right.year, false);
  return collator.compare(left.title, right.title);
}

/** Papers narrowed by relevance and criteria, then ordered by `sort` (ties keep Paper Finder's
 * relevance order). */
export function filterAndSortPapers(
  papers: readonly PaperV2[],
  options: {
    sort: SortKey;
    minRelevance: MinRelevance;
    requiredCriteria: ReadonlySet<string>;
  },
): PaperV2[] {
  const minLevel = Number(options.minRelevance);
  const matching = papers
    .map((paper, index) => ({ paper, index }))
    .filter(({ paper }) => {
      if (minLevel > 0 && (effectiveRelevanceLevel(paper) ?? -1) < minLevel) return false;
      return meetsRequiredCriteria(paper, options.requiredCriteria);
    });

  const { sort } = options;
  if (sort === "relevance") {
    return matching.map(({ paper }) => paper);
  }

  return matching
    .sort((left, right) => compareBySort(left.paper, right.paper, sort) || left.index - right.index)
    .map(({ paper }) => paper);
}
