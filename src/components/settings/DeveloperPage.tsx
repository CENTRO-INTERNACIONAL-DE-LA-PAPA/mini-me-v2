import { PageTitle, SheetSection } from "../shell/Sheet";
import { ListRow } from "../shell/ListRow";

import { Empty, EmptyDescription } from "@/components/ui/empty";
import { Button } from "@/components/ui/button";

import { Input } from "@/components/ui/input";

import { useState, type FormEvent } from "react";

import { api, errorMessage } from "../../api";

import type { AiSettings, ReplyDebugSettings } from "../../protocol/types";

import { refreshJevDebug, type JevDebug } from "../../hooks/useJevDebug";
import { refreshReplyDebug } from "../../hooks/useReplyDebug";
import { reloadFeatureFlags, useFeatureFlags } from "../../hooks/useFeatureFlags";
import { refreshMiniMes } from "../../hooks/useMiniMes";

import { ConfirmButton } from "../shell/Confirm";

import { AccountCard, SettingRow, StatusLabel, SwitchRow } from "./SettingRows";

/** The options for developing and testing Mini-Me. Listed only while Developer mode is on. */
export function DeveloperPage({
  settings,
  onChanged,
  onOpenAvatars,
  onOpenComponents,
  projectId,
}: {
  settings: AiSettings;
  onChanged: () => void;
  onOpenAvatars: () => void;
  onOpenComponents: () => void;
  projectId?: string;
}) {
  return (
    <>
      <PageTitle className="mb-7"
        title="Developer"
        description="Options for developing and testing Mini-Me. This page is listed while Developer mode (Settings → About) is on."
      />
      <ThresholdRow settings={settings} onChanged={onChanged} />
      <JevDebugRows settings={settings} onChanged={onChanged} />
      <ReplyDebugRows settings={settings} onChanged={onChanged} />
      <DebugDataRow projectId={projectId} />
      <SidecarLogRow />
      <SettingRow
        label="Avatars"
        description="Every avatar base, face, accessory and colour, to try combinations."
      >
        <Button variant="secondary" onClick={onOpenAvatars}>
          Open
        </Button>
      </SettingRow>
      <SettingRow
        label="Components"
        description="Every shared component in each of its states, to check the visual style."
      >
        <Button variant="secondary" onClick={onOpenComponents}>
          Open
        </Button>
      </SettingRow>
      <FeatureFlagsSection />
    </>
  );
}

function reloadFlagGatedLists() {
  reloadFeatureFlags();
  refreshMiniMes();
}

/** Turns feature flags on by ID, and lists the ones that are on, each with Turn off. */
function FeatureFlagsSection() {
  const flags = useFeatureFlags();
  const [id, setId] = useState("");
  const [error, setError] = useState<string | null>(null);

  async function enable(event: FormEvent) {
    event.preventDefault();
    try {
      await api.unlockFeatureFlag(id);
      setId("");
      reloadFlagGatedLists();
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  async function turnOff(id: string) {
    try {
      await api.lockFeatureFlag(id);
      reloadFlagGatedLists();
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <SheetSection className="mt-7 first:mt-0"
      title="Feature flags"
      description="Experimental features this version carries switched off."
    >
      <form onSubmit={enable}>
        <SettingRow
          label="ID"
          htmlFor="feature-id"
          description="Enter a feature's ID to turn it on."
          error={error}
        >
          <Input
            id="feature-id"
            className="w-56"
            value={id}
            onChange={(e) => {
              setId(e.target.value);
              setError(null);
            }}
            placeholder="Feature ID"
            autoComplete="off"
            spellCheck={false}
          />
          <Button type="submit" disabled={id.trim() === ""}>
            Enable
          </Button>
        </SettingRow>
      </form>
      {flags.length === 0 ? (
        <Empty>
          <EmptyDescription>No feature flags are on.</EmptyDescription>
        </Empty>
      ) : (
        <>
          <h4 className="mt-5 mb-2 text-meta font-medium text-muted-foreground">Active</h4>
          <AccountCard render={<ul />}>
            {flags.map((flag) => (
              <li key={flag.id} className="border-b border-border last:border-b-0">
                <ListRow
                  name={flag.name}
                  meta={flag.description}
                  trailing={
                    <>
                      <StatusLabel on>On</StatusLabel>
                      <Button variant="secondary" onClick={() => void turnOff(flag.id)}>
                        Turn off
                      </Button>
                    </>
                  }
                />
              </li>
            ))}
          </AccountCard>
        </>
      )}
    </SheetSection>
  );
}

function ThresholdRow({ settings, onChanged }: { settings: AiSettings; onChanged: () => void }) {
  const [threshold, setThreshold] = useState(String(settings.threshold));
  const [status, setStatus] = useState<string | null>(null);
  const value = Number(threshold);
  const valid = threshold.trim() !== "" && value >= 0 && value <= 1;

  async function save(event: FormEvent) {
    event.preventDefault();
    try {
      await api.setRoutingThreshold(value);
      setStatus("Saved.");
      onChanged();
    } catch (e) {
      setStatus(errorMessage(e));
    }
  }

  return (
    <form onSubmit={save}>
      <SettingRow
        label="Jev's confidence threshold"
        htmlFor="threshold"
        description={
          <>
            From 0 to 1. When Jev is less sure than this of its choice, Assistant answers
            instead, and Jev adds no reaction.
          </>
        }
        status={status}
      >
        <Input
          id="threshold"
          type="number"
          min={0}
          max={1}
          step={0.05}
          className="w-24"
          value={threshold}
          aria-invalid={!valid}
          onChange={(e) => {
            setThreshold(e.target.value);
            setStatus(null);
          }}
        />
        <Button type="submit" variant="secondary" disabled={!valid || value === settings.threshold}>
          Save
        </Button>
      </SettingRow>
    </form>
  );
}

/** Switches for Jev's debug record under each message; each part is stored only while on. */
function JevDebugRows({ settings, onChanged }: { settings: AiSettings; onChanged: () => void }) {
  async function set(part: keyof JevDebug, checked: boolean) {
    await (part === "answers" ? api.setShowJevAnswers(checked) : api.setShowJevAsked(checked));
    const shown = { answers: settings.show_answers, asked: settings.show_asked };
    refreshJevDebug({ ...shown, [part]: checked });
    onChanged();
  }

  return (
    <>
      <SwitchRow
        id="show-jev-answers"
        label="Show Jev's answers"
        description="Stores Jev's answers and shows them under each message."
        checked={settings.show_answers}
        onChange={(checked) => set("answers", checked)}
      />
      <SwitchRow
        id="show-jev-asked"
        label="Show what Jev was asked"
        description="Stores the questions and options sent to Jev and shows them under each message."
        checked={settings.show_asked}
        onChange={(checked) => set("asked", checked)}
      />
    </>
  );
}

/** The switches for the parts of each reply's debug records. */
function ReplyDebugRows({ settings, onChanged }: { settings: AiSettings; onChanged: () => void }) {
  async function set(part: keyof ReplyDebugSettings, checked: boolean) {
    const debug = { ...settings.debug, [part]: checked };
    await api.setReplyDebug(debug);
    refreshReplyDebug(debug);
    onChanged();
  }

  const row = (part: keyof ReplyDebugSettings, label: string, description: string) => (
    <SwitchRow
      id={`debug-${part}`}
      label={label}
      description={description}
      checked={settings.debug[part]}
      onChange={(checked) => set(part, checked)}
    />
  );

  return (
    <>
      {row(
        "reply_input",
        "Show what the AI read",
        "Stores what each model call read and shows it under each reply.",
      )}
      {row(
        "reply_details",
        "Show model call details",
        "Stores each model call's provider, model, time and tokens, shown under each reply.",
      )}
      {row(
        "reply_tools",
        "Show tool calls",
        "Stores each tool the AI calls, with arguments and result, shown under each reply.",
      )}
    </>
  );
}

/** Clears the open Project's debug records, after asking. */
function DebugDataRow({ projectId }: { projectId?: string }) {
  const [status, setStatus] = useState<string | null>(null);

  async function clear() {
    if (!projectId) return;
    try {
      await api.clearDebugRecords(projectId);
      setStatus("Cleared");
    } catch (e) {
      setStatus(errorMessage(e));
    }
  }

  return (
    <SettingRow
      label="Debug data"
      description={
        projectId
          ? "Deletes the debug records stored in the open Project."
          : "Open a Project to clear its debug records."
      }
      status={status}
    >
      <ConfirmButton
        trigger={<Button variant="secondary" disabled={!projectId} />}
        question="Delete every debug record of this Project?"
        action="Clear"
        onConfirm={() => void clear()}
      >
        Clear
      </ConfirmButton>
    </SettingRow>
  );
}

/** Opens the sidecar log, where the sidecar's errors and the core's notes about it go. */
function SidecarLogRow() {
  const [error, setError] = useState<string | null>(null);
  return (
    <SettingRow
      label="Sidecar log"
      description="The sidecar's errors and the core's notes about it."
      error={error}
    >
      <Button
        variant="secondary"
        onClick={() => {
          setError(null);
          api.openSidecarLog().catch((e) => setError(errorMessage(e)));
        }}
      >
        Open
      </Button>
    </SettingRow>
  );
}
