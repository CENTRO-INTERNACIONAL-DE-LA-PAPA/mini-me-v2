import { Hint } from "../shell/Hint";
import { PageTitle, SheetSection } from "../shell/Sheet";

import { Button } from "@/components/ui/button";

import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";

import { RefreshCwIcon } from "lucide-react";
import { useState, type FormEvent } from "react";

import { api, errorMessage } from "../../api";
import { useLoad } from "../../hooks/useLoad";

import type { CodeApproval, QuartoStatus } from "../../protocol/types";

import { recheckQuarto, showQuarto, useQuarto } from "../../hooks/useQuarto";
import { refreshUserProfile, useUserProfile } from "../../hooks/useUserProfile";

import { SettingRow, SwitchRow } from "./SettingRows";

export function GeneralPage() {
  return (
    <>
      <PageTitle
        className="mb-7"
        title="General"
        description="About you, how Home looks, and how code runs."
      />
      <SheetSection className="mt-7 first:mt-0"
        title="You"
        description="What Mini-Me knows about you. It stays on this computer and is not sent to AI models."
      >
        <NameRow />
      </SheetSection>
      <SheetSection className="mt-7 first:mt-0" title="Home">
        <HomeMiniMesRow />
      </SheetSection>
      <SheetSection className="mt-7 first:mt-0"
        title="Documents"
        description="Documents are edited and rendered with the Quarto installed on this computer."
      >
        <QuartoRow />
      </SheetSection>
      <SheetSection className="mt-7 first:mt-0" title="Code">
        <CodeApprovalRow />
      </SheetSection>
      <SheetSection className="mt-7 first:mt-0" title="Files">
        <VersionLimitRow />
      </SheetSection>
    </>
  );
}

/** What Settings says about the user's Quarto. */
function quartoSummary(status: QuartoStatus): string {
  switch (status.state) {
    case "found":
      return `Quarto ${status.version} is installed at ${status.path}.`;
    case "too_old":
      return `Quarto ${status.version} at ${status.path} is too old; version ${status.minimum} or later is needed.`;
    case "broken":
      return `Quarto could not be run at ${status.path}.`;
    case "missing":
      return "Quarto was not found. Install it from quarto.org to edit documents, or set where it is.";
  }
}

function QuartoRow() {
  const status = useQuarto();
  if (!status) return null;
  // Keyed by the chosen location so the field starts from it again after each change.
  return <QuartoForm key={status.chosen ? (status.path ?? "") : ""} status={status} />;
}

function QuartoForm({ status }: { status: QuartoStatus }) {
  const chosen = status.chosen ? (status.path ?? "") : "";
  const [path, setPath] = useState(chosen);
  const [error, setError] = useState<string | null>(null);

  async function change(next: string | null) {
    try {
      showQuarto(await api.setQuartoPath(next));
      setError(null);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        void change(path);
      }}
    >
      <SettingRow
        label="Quarto"
        htmlFor="quarto-path"
        description={quartoSummary(status)}
        error={error}
      >
        <Input
          id="quarto-path"
          className="w-56"
          value={path}
          onChange={(e) => {
            setPath(e.target.value);
            setError(null);
          }}
          placeholder="Where Quarto is"
        />
        <Button type="submit" disabled={path.trim() === chosen}>
          Save
        </Button>
        {status.chosen && (
          <Button type="button" variant="secondary" onClick={() => void change(null)}>
            Clear
          </Button>
        )}
        <Hint label="Check again">
          <Button
            type="button"
            variant="secondary"
            size="icon"
            aria-label="Check again"
            onClick={recheckQuarto}
          >
            <RefreshCwIcon />
          </Button>
        </Hint>
      </SettingRow>
    </form>
  );
}

function NameRow() {
  const profile = useUserProfile();
  if (!profile) return null;
  // Keyed by the saved name so the field starts from it again after each save.
  return (
    <NameForm
      key={profile.name ?? ""}
      saved={profile.name ?? ""}
      unreadable={profile.unreadable}
    />
  );
}

function NameForm({ saved, unreadable }: { saved: string; unreadable: string | null }) {
  const [name, setName] = useState(saved);
  const [status, setStatus] = useState<string | null>(null);

  async function save(event: FormEvent) {
    event.preventDefault();
    try {
      refreshUserProfile(await api.saveUserName(name));
    } catch (e) {
      setStatus(errorMessage(e));
    }
  }

  return (
    <form onSubmit={save}>
      <SettingRow
        label="Your name"
        htmlFor="user-name"
        description="Shown in Home's greeting and on your files. Leave it empty to show no name."
        error={
          unreadable ? (
            <>
              user-profile.json in the app's config folder could not be read ({unreadable}), so it
              is left unchanged. Fix or remove it, then restart Mini-Me.
            </>
          ) : (
            status
          )
        }
      >
        <Input
          id="user-name"
          className="w-56"
          value={name}
          onChange={(e) => {
            setName(e.target.value);
            setStatus(null);
          }}
          placeholder="Your name"
          disabled={unreadable !== null}
        />
        <Button type="submit" disabled={unreadable !== null || name.trim() === saved}>
          Save
        </Button>
      </SettingRow>
    </form>
  );
}

function HomeMiniMesRow() {
  const {
    value: show,
    setValue: setShow,
    error,
  } = useLoad(() => api.getHomeSettings().then((home) => home.show_mini_mes), []);

  return (
    <SwitchRow
      id="home-mini-mes"
      label="Show Mini-Mes on Home"
      description="Every Mini-Me drops onto Home when it opens, and you can grab and throw them."
      checked={show ?? false}
      disabled={show === undefined}
      error={error}
      onChange={async (checked) => {
        await api.setShowHomeMiniMes(checked);
        setShow(checked);
      }}
    />
  );
}

const CODE_APPROVALS: { id: CodeApproval; name: string }[] = [
  { id: "ask", name: "Ask before each run" },
  { id: "automatic", name: "Run automatically" },
];

function CodeApprovalRow() {
  const { value: approval, setValue: setApproval, error } = useLoad(api.getCodeApproval, []);
  const [status, setStatus] = useState<string | null>(null);

  return (
    <SettingRow
      label="Code runs"
      description="Whether a Mini-Me asks you before it runs the Python it wrote."
      error={status ?? error}
    >
      <Select
        value={approval ?? null}
        disabled={approval === undefined}
        onValueChange={async (value) => {
          try {
            await api.setCodeApproval(value as CodeApproval);
            setApproval(value as CodeApproval);
            setStatus(null);
          } catch (e) {
            setStatus(errorMessage(e));
          }
        }}
      >
        <SelectTrigger aria-label="Code runs" className="w-52">
          <SelectValue>
            {(value: CodeApproval) => CODE_APPROVALS.find((a) => a.id === value)?.name}
          </SelectValue>
        </SelectTrigger>
        <SelectContent>
          {CODE_APPROVALS.map((a) => (
            <SelectItem key={a.id} value={a.id}>
              {a.name}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </SettingRow>
  );
}

const MIN_VERSION_LIMIT = 5;
const MAX_VERSION_LIMIT = 0xffffffff;
const VERSION_LIMIT_DESCRIPTION =
  "Mini-Me asks before deleting older versions. The Original is always kept.";

function VersionLimitRow() {
  const {
    value: limit,
    setValue: setLimit,
    error,
  } = useLoad(() => api.getFilesSettings().then((files) => files.version_limit), []);

  if (limit === undefined) {
    return error ? (
      <SettingRow
        label="Versions before Mini-Me asks"
        description={VERSION_LIMIT_DESCRIPTION}
        error={error}
      >
        {null}
      </SettingRow>
    ) : null;
  }
  // Keyed by the saved limit so the field resets to it after each save.
  return <VersionLimitForm key={limit} saved={limit} onSaved={setLimit} />;
}

function VersionLimitForm({
  saved,
  onSaved,
}: {
  saved: number;
  onSaved: (limit: number) => void;
}) {
  const [typed, setTyped] = useState(String(saved));
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const trimmed = typed.trim();
  const value = Number(trimmed);
  const valid =
    trimmed !== "" &&
    Number.isInteger(value) &&
    value >= MIN_VERSION_LIMIT &&
    value <= MAX_VERSION_LIMIT;

  async function save(event: FormEvent) {
    event.preventDefault();
    if (saving || !valid || value === saved) return;
    setSaving(true);
    setError(null);
    try {
      const updated = await api.setVersionLimit(value);
      onSaved(updated.version_limit);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setSaving(false);
    }
  }

  return (
    <form onSubmit={save} noValidate>
      <SettingRow
        label="Versions before Mini-Me asks"
        htmlFor="version-limit"
        description={VERSION_LIMIT_DESCRIPTION}
        error={!valid ? `Enter a whole number of at least ${MIN_VERSION_LIMIT}.` : error}
      >
        <Input
          id="version-limit"
          type="number"
          min={MIN_VERSION_LIMIT}
          step={1}
          className="w-24 tabular-nums"
          value={typed}
          aria-invalid={!valid}
          disabled={saving}
          onChange={(e) => {
            setTyped(e.target.value);
            setError(null);
          }}
        />
        <Button type="submit" disabled={saving || !valid || value === saved}>
          Save
        </Button>
      </SettingRow>
    </form>
  );
}
