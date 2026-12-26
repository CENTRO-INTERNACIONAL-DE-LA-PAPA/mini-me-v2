import { Button } from "@/components/ui/button";
import { Empty, EmptyDescription } from "@/components/ui/empty";
import { MetaParts } from "@/components/ui/meta-parts";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { CheckIcon, MinusIcon, XIcon } from "lucide-react";
import { useMemo, useState } from "react";
import { Hint } from "../shell/Hint";
import { ComponentCard } from "./ComponentCard";
import { openLink, webUrl } from "./links";
import {
  MET_CRITERION_LEVEL,
  MIN_RELEVANCE_LABELS,
  MIN_RELEVANCE_OPTIONS,
  SHOWN_SOURCES,
  SORT_LABELS,
  SORT_OPTIONS,
  byline,
  filterAndSortPapers,
  hasFilterableRelevance,
  orderedCriteria,
  relevanceDisplay,
  type CriterionJudgement,
  type MinRelevance,
  type PaperSourcesV2Data,
  type PaperV1,
  type PaperV2,
  type SortKey,
} from "./paper-sources-model";
import { ResultCard } from "./ResultCard";
import type { Renderers } from "./types";

function PaperSourcesV1({ preview }: { preview: unknown }) {
  const { papers } = preview as { papers: PaperV1[] };
  const [all, setAll] = useState(false);
  const shown = all ? papers : papers.slice(0, SHOWN_SOURCES);
  return (
    <section aria-label="Sources" className="flex flex-col gap-2">
      {shown.map((paper, index) => (
        <ResultCard
          key={index}
          title={paper.title}
          url={webUrl(paper.url)}
          byline={byline(paper)}
          description={paper.reason}
        />
      ))}
      {papers.length > SHOWN_SOURCES && (
        <Button variant="secondary" className="self-start" onClick={() => setAll(!all)}>
          {all ? "Show fewer" : `Show all sources (${papers.length})`}
        </Button>
      )}
    </section>
  );
}

function CriterionMark({ criterion }: { criterion: CriterionJudgement }) {
  if (criterion.relevance >= MET_CRITERION_LEVEL) {
    return (
      <Hint label="Meets criterion">
        <span className="inline-flex items-center gap-1 text-foreground">
          <CheckIcon aria-hidden className="size-3.5 shrink-0" />
          <span>{criterion.name}</span>
        </span>
      </Hint>
    );
  }
  if (criterion.relevance === 1) {
    return (
      <Hint label="Partially meets criterion">
        <span className="inline-flex items-center gap-1 text-muted-foreground">
          <MinusIcon aria-hidden className="size-3.5 shrink-0" />
          <span>{criterion.name}</span>
        </span>
      </Hint>
    );
  }
  return (
    <Hint label="Does not meet criterion">
      <span className="inline-flex items-center gap-1 text-muted-foreground opacity-60">
        <XIcon aria-hidden className="size-3.5 shrink-0" />
        <span>{criterion.name}</span>
      </span>
    </Hint>
  );
}

function PaperRow({
  paper,
  searchCriteria,
}: {
  paper: PaperV2;
  searchCriteria: readonly string[];
}) {
  const url = webUrl(paper.url);
  const relevance = relevanceDisplay(paper);
  const criteria = orderedCriteria(paper, searchCriteria);
  const heading = "line-clamp-2 text-left text-ui font-semibold text-foreground";
  const relevanceNode = relevance && (
    <span
      className={
        relevance.level === 3
          ? "font-medium text-mm-ink"
          : relevance.level === 2
            ? "font-medium text-ink-2"
            : "tabular-nums"
      }
    >
      {relevance.label}
    </span>
  );

  return (
    <article className="flex flex-col gap-1 border-b border-border px-4 py-3 last:border-b-0">
      {url ? (
        <Hint label={url}>
          <button
            type="button"
            className={`${heading} cursor-pointer underline-offset-2 hover:underline`}
            onClick={() => openLink(url)}
          >
            {paper.title}
          </button>
        </Hint>
      ) : (
        <span className={heading}>{paper.title}</span>
      )}
      <span className="text-meta text-muted-foreground">
        <MetaParts parts={[relevanceNode, byline(paper)]} />
      </span>
      {paper.reason && <span className="line-clamp-3 text-meta text-ink-2">{paper.reason}</span>}
      {criteria.length > 0 && (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1 pt-1 text-meta">
          {criteria.map((criterion) => (
            <CriterionMark key={criterion.name} criterion={criterion} />
          ))}
        </div>
      )}
    </article>
  );
}

function PaperControls({
  sort,
  onSortChange,
  minRelevance,
  onMinRelevanceChange,
  showRelevanceFilter,
  criteria,
  requiredCriteria,
  onToggleCriterion,
  filteredCount,
  totalCount,
}: {
  sort: SortKey;
  onSortChange: (value: SortKey) => void;
  minRelevance: MinRelevance;
  onMinRelevanceChange: (value: MinRelevance) => void;
  showRelevanceFilter: boolean;
  criteria: readonly string[];
  requiredCriteria: ReadonlySet<string>;
  onToggleCriterion: (name: string) => void;
  filteredCount: number;
  totalCount: number;
}) {
  const isFiltered = minRelevance !== "0" || requiredCriteria.size > 0;
  return (
    <div className="flex flex-col gap-2 border-b border-border px-4 py-3">
      <div className="flex flex-wrap items-center gap-2">
        <Select value={sort} onValueChange={(value) => value && onSortChange(value as SortKey)}>
          <SelectTrigger size="sm" aria-label="Sort papers">
            <SelectValue>{(value: SortKey) => SORT_LABELS[value]}</SelectValue>
          </SelectTrigger>
          <SelectContent align="start" className="w-auto min-w-(--anchor-width)">
            {SORT_OPTIONS.map((key) => (
              <SelectItem key={key} value={key}>
                {SORT_LABELS[key]}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        {showRelevanceFilter && (
          <Select
            value={minRelevance}
            onValueChange={(value) => value && onMinRelevanceChange(value as MinRelevance)}
          >
            <SelectTrigger size="sm" aria-label="Filter by relevance">
              <SelectValue>{(value: MinRelevance) => MIN_RELEVANCE_LABELS[value]}</SelectValue>
            </SelectTrigger>
            <SelectContent align="start" className="w-auto min-w-(--anchor-width)">
              {MIN_RELEVANCE_OPTIONS.map((key) => (
                <SelectItem key={key} value={key}>
                  {MIN_RELEVANCE_LABELS[key]}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        )}
        {isFiltered && (
          <span className="ml-auto text-meta text-muted-foreground tabular-nums">
            Showing {filteredCount} of {totalCount}
          </span>
        )}
      </div>
      {criteria.length > 0 && (
        <div className="flex flex-wrap items-center gap-2 [--card-edge:var(--border)]">
          <span className="text-meta text-muted-foreground">Criteria</span>
          {criteria.map((name) => {
            const active = requiredCriteria.has(name);
            return (
              <Button
                key={name}
                variant="secondary"
                size="xs"
                aria-pressed={active}
                onClick={() => onToggleCriterion(name)}
              >
                {active && <CheckIcon aria-hidden />}
                {name}
              </Button>
            );
          })}
        </div>
      )}
    </div>
  );
}

function PaperSourcesV2({ preview }: { preview: unknown }) {
  const data = preview as PaperSourcesV2Data;
  const papers = useMemo(() => data.papers ?? [], [data.papers]);
  const criteria = useMemo(() => data.criteria ?? [], [data.criteria]);
  const [sort, setSort] = useState<SortKey>("relevance");
  const [minRelevance, setMinRelevance] = useState<MinRelevance>("0");
  const [requiredCriteria, setRequiredCriteria] = useState<Set<string>>(() => new Set());
  const [all, setAll] = useState(false);

  const showRelevanceFilter = useMemo(() => hasFilterableRelevance(papers), [papers]);
  const filtered = useMemo(
    () => filterAndSortPapers(papers, { sort, minRelevance, requiredCriteria }),
    [papers, sort, minRelevance, requiredCriteria],
  );
  const shown = all ? filtered : filtered.slice(0, SHOWN_SOURCES);

  function toggleCriterion(name: string) {
    setRequiredCriteria((current) => {
      const next = new Set(current);
      if (next.has(name)) next.delete(name);
      else next.add(name);
      return next;
    });
  }

  const footer =
    filtered.length > SHOWN_SOURCES ? (
      <Button
        variant="secondary"
        size="sm"
        className="[--card-edge:var(--border)]"
        onClick={() => setAll(!all)}
      >
        {all ? "Show fewer" : `Show all sources (${filtered.length})`}
      </Button>
    ) : undefined;

  return (
    <ComponentCard render={<section />} aria-label="Sources" className="gap-0 p-0" footer={footer}>
      <PaperControls
        sort={sort}
        onSortChange={setSort}
        minRelevance={minRelevance}
        onMinRelevanceChange={setMinRelevance}
        showRelevanceFilter={showRelevanceFilter}
        criteria={criteria}
        requiredCriteria={requiredCriteria}
        onToggleCriterion={toggleCriterion}
        filteredCount={filtered.length}
        totalCount={papers.length}
      />
      {shown.length > 0 ? (
        shown.map((paper, index) => (
          <PaperRow key={index} paper={paper} searchCriteria={criteria} />
        ))
      ) : (
        <Empty className="py-6">
          <EmptyDescription>No papers match these filters.</EmptyDescription>
        </Empty>
      )}
    </ComponentCard>
  );
}

export const renderers: Renderers = {
  1: PaperSourcesV1,
  2: PaperSourcesV2,
};
