import { PageTitle, SheetSection } from "../shell/Sheet";
import { ListRow } from "../shell/ListRow";

import { Empty, EmptyDescription } from "@/components/ui/empty";
import { Button } from "@/components/ui/button";

import { Input } from "@/components/ui/input";
import { FieldError } from "@/components/ui/field";
import { Switch } from "@/components/ui/switch";

import { useState, type FormEvent } from "react";

import { api, errorMessage } from "../../api";

import type { AiSettings } from "../../protocol/types";

import { refreshShowDebug } from "../../hooks/useShowDebug";
import { reloadFeatureFlags, useFeatureFlags } from "../../hooks/useFeatureFlags";
import { refreshMiniMes } from "../../hooks/useMiniMes";

import { ConfirmButton } from "../shell/Confirm";

import { AccountCard, SettingRow, SwitchRow } from "./SettingRows";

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
      <PageTitle
        className="mb-7"
        title="Developer"
        description="Options for developing and testing Mini-Me. This page is listed while Developer mode (Settings → About) is on."
      />
      <ThresholdRow settings={settings} onChanged={onChanged} />
      <ShowDebugRow settings={settings} onChanged={onChanged} />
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

/** Lists feature flags by ID where the app asks for one, and switches each listed flag. */
function FeatureFlagsSection() {
  const { flags, entering_ids } = useFeatureFlags();
  const [id, setId] = useState("");
  const [error, setError] = useState<string | null>(null);

  async function add(event: FormEvent) {
    event.preventDefault();
    try {
      await api.addFeatureFlag(id);
      setId("");
      reloadFlagGatedLists();
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  async function set(id: string, on: boolean) {
    try {
      await api.setFeatureFlag(id, on);
      reloadFlagGatedLists();
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <SheetSection
      className="mt-7 first:mt-0"
      title="Feature flags"
      description="Experimental features this version carries switched off."
    >
      {entering_ids && (
        <form onSubmit={add}>
          <SettingRow
            label="ID"
            htmlFor="feature-id"
            description="Enter a feature's ID to add it, switched on."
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
              Add
            </Button>
          </SettingRow>
        </form>
      )}
      {flags.length === 0 ? (
        <Empty>
          <EmptyDescription>
            {entering_ids
              ? "No feature flags are added."
              : "This version carries no feature flags."}
          </EmptyDescription>
        </Empty>
      ) : (
        <div className={entering_ids ? "mt-5" : undefined}>
          <AccountCard render={<ul />}>
            {flags.map((flag) => (
              <li key={flag.id} className="border-b border-border last:border-b-0">
                <ListRow
                  name={flag.name}
                  meta={flag.description}
                  trailing={
                    <Switch
                      aria-label={flag.name}
                      checked={flag.on}
                      onCheckedChange={(on) => void set(flag.id, on)}
                    />
                  }
                />
              </li>
            ))}
          </AccountCard>
        </div>
      )}
      {!entering_ids && error && <FieldError className="mt-2">{error}</FieldError>}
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
            From 0 to 1. When Jev is less sure than this of its choice, Assistant answers instead,
            and Jev adds no reaction.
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

function ShowDebugRow({ settings, onChanged }: { settings: AiSettings; onChanged: () => void }) {
  async function set(checked: boolean) {
    await api.setShowDebug(checked);
    refreshShowDebug(checked);
    onChanged();
  }

  return (
    <SwitchRow
      id="show-debug"
      label="Show debug"
      description="Shows what Jev and each AI model did under every message."
      checked={settings.show_debug}
      onChange={set}
    />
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
