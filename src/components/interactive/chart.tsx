import { ComponentCard } from "./ComponentCard";
import { lazy, Suspense, useMemo, useReducer, useState } from "react";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import type { Renderers, RendererProps } from "./catalogue";
import { FeatureButton } from "./featuring";
import { ComponentLogicBand, ComponentLogicToggle } from "./logic";
import { api } from "../../api";
import { useHeaderNotice } from "./HeaderNotice";
import { announceFilesChanged } from "../../hooks/useFilesChanged";
import { useProjectFile } from "../chat/existingFiles";
import { useStaleFileRead } from "../chat/staleFileReads";
import { ItemMenu, type MenuAction } from "../shell/ItemMenu";
import {
  chartReducer,
  initialState,
  legendOf,
  parseChart,
  SERIES_TOKENS,
  sampleOf,
  seriesColour,
} from "./chart-model";

// Plot and D3 load only when a chart is shown.
const ChartFigure = lazy(() => import("./chart-figure"));

const numberFormat = new Intl.NumberFormat();

const PALETTE = SERIES_TOKENS.map((name) => `var(${name})`);

/** A chart card: title, figure, sample note, and a legend that hides and shows values. */
function ChartView({
  preview,
  sourceAssetId,
  color,
  componentId,
  projectId,
}: Pick<RendererProps, "preview" | "sourceAssetId" | "color" | "componentId" | "projectId">) {
  const chart = useMemo(() => parseChart(preview), [preview]);
  const legend = useMemo(() => legendOf(chart), [chart]);
  const [state, dispatch] = useReducer(chartReducer(legend), initialState);
  const sample = sampleOf(chart);
  const existing = useProjectFile(sourceAssetId ?? null);
  const staleRead = useStaleFileRead(sourceAssetId);
  const stale = existing.exists ? staleRead : null;
  const sourceName = (existing.exists ? existing.file?.name : undefined) ?? stale?.read.asset_name;
  const first = chart.description.colour ?? color ?? "var(--primary)";
  const notice = useHeaderNotice();
  const [logicOpen, setLogicOpen] = useState(false);

  const actions: MenuAction[] = projectId
    ? [
        {
          label: "Save to Files",
          onSelect: async () => {
            // Plot loads only when a chart is drawn or saved.
            const { chartImage } = await import("./chart-image");
            const svg = chartImage(chart, state, color);
            const saved = await api.saveChartSvg(projectId, chart.title ?? "", svg);
            announceFilesChanged(projectId);
            notice.tell(`Saved as ${saved.name}`);
          },
        },
      ]
    : [];

  const sampleFooter = sample ? (
    <p>
      Sample of {numberFormat.format(sample.shown)} of {numberFormat.format(sample.total)} points
    </p>
  ) : undefined;
  const sourceFooter = stale ? (
    <p>
      From{" "}
      <Button
        variant="link"
        onClick={stale.openVersions}
        className="text-meta font-medium text-ink-2"
      >
        {sourceName} (Earlier version)
      </Button>
    </p>
  ) : undefined;
  let footer = sampleFooter ?? sourceFooter;
  if (sampleFooter && sourceFooter) {
    footer = (
      <div className="flex flex-wrap items-baseline gap-x-4 gap-y-1">
        {sampleFooter}
        {sourceFooter}
      </div>
    );
  }

  return (
    <ComponentCard
      render={<section />}
      aria-label={chart.title || "Chart"}
      title={chart.title}
      actions={
        <>
          {notice.shown}
          <ComponentLogicToggle
            componentId={componentId}
            open={logicOpen}
            onToggle={() => setLogicOpen((open) => !open)}
          />
          <FeatureButton componentId={componentId} />
          {actions.length > 0 && <ItemMenu name={chart.title || "this chart"} actions={actions} />}
        </>
      }
      footer={footer}
    >
      {logicOpen && <ComponentLogicBand componentId={componentId} />}
      <div className="px-4 pt-3 pb-2">
        <Suspense fallback={<div className="min-h-[300px]" />}>
          <ChartFigure chart={chart} state={state} color={color} />
        </Suspense>
      </div>
      {legend && (
        <ul aria-label={legend.column} className="flex flex-wrap gap-1 px-3 pb-3">
          {legend.values.map((name, index) => {
            const hidden = state.hidden.includes(name);
            return (
              <li key={name}>
                <Button
                  variant="ghost"
                  size="xs"
                  aria-pressed={!hidden}
                  className={cn(
                    "aria-pressed:bg-transparent aria-pressed:text-ink-2",
                    hidden && "text-muted-foreground line-through",
                  )}
                  onClick={() => dispatch({ type: "toggleValue", value: name })}
                >
                  <span
                    aria-hidden
                    className={cn("size-2.5 rounded-full", hidden && "opacity-30")}
                    style={{ background: seriesColour(index, first, PALETTE) }}
                  />
                  {name}
                </Button>
              </li>
            );
          })}
        </ul>
      )}
    </ComponentCard>
  );
}

export const renderers: Renderers = {
  2: ({ preview, sourceAssetId, color, componentId, projectId }) => (
    <ChartView
      preview={preview}
      sourceAssetId={sourceAssetId}
      color={color}
      componentId={componentId}
      projectId={projectId}
    />
  ),
};
