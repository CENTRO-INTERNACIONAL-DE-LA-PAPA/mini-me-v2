import { cn } from "@/lib/utils";
import { LabelledField } from "../shell/LabelledField";
import { ConfirmButton } from "../shell/Confirm";
import { Empty, EmptyDescription } from "@/components/ui/empty";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { DicesIcon } from "lucide-react";
import { useMemo, useState } from "react";
import { api } from "../../api";
import { MINI_ME_GROUPS } from "../../protocol/references";
import type { MiniMeDefinition, MiniMeGroup, WorkflowStep } from "../../protocol/types";
import { Avatar } from "../avatar/Avatar";
import { ColorPicker } from "../avatar/ColorPicker";
import { DownloadAvatarMenu } from "../avatar/DownloadAvatarMenu";
import { COLOR_FAMILIES, hueOf, miniMeColors, randomFamily } from "../avatar/palette";
import { PartTabs } from "../avatar/PartGrid";
import { randomAvatar } from "../avatar/parts";
import { NIL_ID } from "./library";
import { Hint } from "../shell/Hint";
import {
  EditorHeader,
  EDITOR_BODY,
  EditorPage,
  List,
  OriginBadge,
  Row,
  SaveButton,
  TraitIcon,
} from "./LibraryParts";
import { MainSheet } from "../shell/Sheet";
import type { MiniMeView, View } from "../shell/view";
import { refreshMiniMes } from "../../hooks/useMiniMes";
import { StepInspector } from "../workflow/StepInspector";
import { WorkflowCanvas } from "../workflow/WorkflowCanvas";
import { traitIds } from "../workflow/workflowEdit";
import { useDefinitionDraft } from "./useDefinitionDraft";

/** What the editor's tab tooltips say. */
const TRAIT_TOOLTIP = "What this Mini-Me can do";
const WORKFLOW_TOOLTIP = "The steps this Mini-Me follows to answer, and in what order";

const yellow = COLOR_FAMILIES.find((f) => f.name === "Yellow")!;

const EMPTY: MiniMeDefinition = {
  id: NIL_ID,
  name: "",
  description: "",
  colors: miniMeColors(yellow),
  avatar: { base: "classic", eyes: "normal", mouth: "smile" },
  group: "thinking",
  built_in: false,
  workflow: { steps: [] },
};

/** A Mini-Me's editor: `id` opens one, `from` starts a copy of one, neither a new Mini-Me.
 * It fills the main area, so the Workflow canvas can take the remaining height. */
export function MiniMeEditor({
  id,
  from,
  kept,
  keptTab,
  savedAt,
  onOpen,
  onBack,
}: {
  id?: string;
  from?: string;
  kept?: MiniMeDefinition;
  keptTab?: string;
  savedAt?: number;
  onOpen: (view: View) => void;
  onBack: () => void;
}) {
  const { library, draft, setDraft, problems, save, remove } = useDefinitionDraft({
    id,
    from,
    kept,
    open: (id) => api.getMiniMe(id),
    source: async (from) => ({ ...(await api.getMiniMe(from)), built_in: false }),
    names: (library) => library.mini_mes.map((m) => m.name),
    empty: EMPTY,
    save: api.saveMiniMe,
    remove: api.deleteMiniMe,
    onSaved: (id) => {
      refreshMiniMes();
      onOpen({ kind: "mini-me", id, savedAt: Date.now() });
    },
    onRemoved: () => {
      refreshMiniMes();
      onBack();
    },
  });
  const [selected, setSelected] = useState<string | null>(null);
  const [tab, setTab] = useState(keptTab ?? "appearance");
  const traits = useMemo(
    () =>
      [...(library?.traits ?? [])].sort((a, b) =>
        a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: "base" }),
      ),
    [library],
  );

  if (!library || !draft) {
    return problems ? (
      <MainSheet>
        <EditorPage
          title="Mini-Me"
          back="Mini-Mes"
          actions={null}
          problems={problems}
          onBack={onBack}
        >
          {null}
        </EditorPage>
      </MainSheet>
    ) : null;
  }

  const readOnly = draft.built_in || !!library.unreadable;
  const here: MiniMeView = { kind: "mini-me", id, from, draft, tab };
  const openFromHere = (view: View) =>
    onOpen(view.kind === "trait" ? { ...view, back: here } : view);
  const update = (change: Partial<MiniMeDefinition>) => setDraft({ ...draft, ...change });
  const setSteps = (steps: WorkflowStep[]) => update({ workflow: { steps } });
  const used = traitIds(draft.workflow.steps).flatMap((t) => {
    const found = library.traits.find((x) => x.id === t);
    return found ? [found] : [];
  });

  return (
    <Tabs
      value={tab}
      onValueChange={(value) => setTab(value as string)}
      className="min-h-0 min-w-0 flex-1 flex-row gap-3"
    >
      <MainSheet>
        <EditorHeader
          title={draft.name || "New Mini-Me"}
          icon={<Avatar avatar={draft.avatar} color={draft.colors} size={48} />}
          subtitle={draft.description}
          back="Mini-Mes"
          tabs={
            <TabsList aria-label="Editor">
              <TabsTrigger value="appearance">Appearance</TabsTrigger>
              <Hint label={WORKFLOW_TOOLTIP}>
                <TabsTrigger value="workflow">Workflow</TabsTrigger>
              </Hint>
              <Hint label={TRAIT_TOOLTIP}>
                <TabsTrigger value="traits">
                  Traits <span className="tabular-nums">{used.length}</span>
                </TabsTrigger>
              </Hint>
            </TabsList>
          }
          actions={
            <>
              <DownloadAvatarMenu
                avatar={draft.avatar}
                color={draft.colors}
                fileName={draft.name || "New Mini-Me"}
              />
              {draft.built_in ? (
                <Button
                  variant="secondary"
                  onClick={() => onOpen({ kind: "mini-me", from: draft.id })}
                >
                  Duplicate
                </Button>
              ) : (
                <>
                  {id && !library.unreadable && (
                    <ConfirmButton
                      trigger={<Button variant="secondary" />}
                      question={`Delete ${draft.name}? This can't be undone.`}
                      onConfirm={remove}
                    >
                      Delete
                    </ConfirmButton>
                  )}
                  <SaveButton
                    saved="Saved Mini-Me"
                    savedAt={savedAt}
                    disabled={readOnly}
                    onSave={save}
                  />
                </>
              )}
            </>
          }
          problems={problems}
          onBack={onBack}
        />
        <TabsContent value="workflow" className={cn(EDITOR_BODY, "flex min-h-0 flex-col")}>
          <WorkflowCanvas
            steps={draft.workflow.steps}
            traits={traits}
            miniMe={draft}
            selectedId={selected}
            editable={!readOnly}
            onSelect={setSelected}
            onChange={setSteps}
          />
        </TabsContent>
        <TabsContent value="traits" className="min-h-0 overflow-y-auto">
          <div className={cn(EDITOR_BODY, "mx-auto max-w-[760px]")}>
            {used.length === 0 ? (
              <Empty>
                <EmptyDescription>
                  Its Workflow runs no Traits yet. Add Trait steps on the Workflow tab.
                </EmptyDescription>
              </Empty>
            ) : (
              <List>
                {used.map((t) => (
                  <Row
                    key={t.id}
                    icon={<TraitIcon icon={t.icon} />}
                    name={t.name}
                    description={t.description}
                    details={<OriginBadge builtIn={t.built_in} />}
                    onOpen={() => openFromHere({ kind: "trait", id: t.id })}
                  />
                ))}
              </List>
            )}
          </div>
        </TabsContent>
        <TabsContent value="appearance" className="min-h-0 overflow-y-auto">
          <div className={cn(EDITOR_BODY, "mx-auto grid max-w-[760px] gap-6")}>
            <Appearance draft={draft} readOnly={readOnly} onChange={update} />
          </div>
        </TabsContent>
      </MainSheet>
      {tab === "workflow" && (
        <StepInspector
          miniMe={draft}
          steps={draft.workflow.steps}
          selectedId={selected}
          traits={traits}
          editable={!readOnly}
          onChange={setSteps}
          onSelect={setSelected}
          onOpen={openFromHere}
        />
      )}
    </Tabs>
  );
}

function Appearance({
  draft,
  readOnly,
  onChange,
}: {
  draft: MiniMeDefinition;
  readOnly: boolean;
  onChange: (change: Partial<MiniMeDefinition>) => void;
}) {
  const hue = hueOf(draft.colors);
  return (
    <>
      <LabelledField label="Name" htmlFor="mini-me-name">
        <Input
          id="mini-me-name"
          value={draft.name}
          disabled={readOnly}
          onChange={(e) => onChange({ name: e.target.value })}
        />
      </LabelledField>
      <LabelledField
        label="Description"
        htmlFor="mini-me-description"
        hint="What it does; Mini-Me reads this to choose who answers a message"
      >
        <Textarea
          id="mini-me-description"
          value={draft.description}
          disabled={readOnly}
          onChange={(e) => onChange({ description: e.target.value })}
        />
      </LabelledField>
      <LabelledField label="Group" hint="The heading it is listed under when you type @">
        <ToggleGroup
          aria-label="Group"
          disabled={readOnly}
          value={[draft.group]}
          onValueChange={(value) =>
            value.length > 0 && onChange({ group: value[0] as MiniMeGroup })
          }
        >
          {MINI_ME_GROUPS.map(({ group, label }) => (
            <ToggleGroupItem key={group} value={group}>
              {label}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
      </LabelledField>
      {!readOnly && (
        <LabelledField label="Look">
          <div className="grid grid-cols-[200px_1fr] items-start gap-8">
            <div className="grid gap-5">
              <Card size="sm" className="items-center">
                <Avatar avatar={draft.avatar} color={draft.colors} size={150} />
              </Card>
              <Button
                variant="secondary"
                onClick={() =>
                  onChange({ avatar: randomAvatar(), colors: miniMeColors(randomFamily()) })
                }
              >
                <DicesIcon />
                Random
              </Button>
              <ColorPicker
                value={{ hue: hue ?? yellow.hue, solid: draft.colors.solid, ink: draft.colors.ink }}
                onChange={(color) => onChange({ colors: miniMeColors(color) })}
              />
            </div>
            <PartTabs
              avatar={draft.avatar}
              color={draft.colors}
              onChange={(avatar) => onChange({ avatar })}
            />
          </div>
        </LabelledField>
      )}
    </>
  );
}
