import { PageTitle, SheetSection } from "../shell/Sheet";
import { ListRow } from "../shell/ListRow";

import { Button } from "@/components/ui/button";

import { Input } from "@/components/ui/input";

import { useEffect, useState, type FormEvent } from "react";

import { api, errorMessage } from "../../api";

import type { Ai2Status, AiSettings, KeyAccount, ProviderId } from "../../protocol/types";

import { ErrorText } from "../shell/ErrorText";

import { AccountCard, StatusLabel } from "./SettingRows";

export const PROVIDERS: { id: ProviderId; name: string }[] = [
  { id: "openai", name: "OpenAI" },
  { id: "anthropic", name: "Anthropic" },
  { id: "google", name: "Google" },
  { id: "openrouter", name: "OpenRouter" },
  { id: "custom", name: "Custom" },
];

const ACCOUNT_NAMES: Partial<Record<KeyAccount, string>> = {
  typesafe: "Typesafe",
  dataverse: "CIP Dataverse",
};

export const providerName = (id: KeyAccount) =>
  ACCOUNT_NAMES[id] ?? PROVIDERS.find((p) => p.id === id)?.name ?? id;

export function AccountsPage({ settings, onChanged }: { settings: AiSettings; onChanged: () => void }) {
  return (
    <>
      <PageTitle className="mb-7"
        title="Accounts"
        description="Services Mini-Me signs in to, and the one that chooses which Mini-Me answers."
      />
      <SheetSection className="mt-7 first:mt-0"
        title="Ai2"
        description="Researcher and Theorist use Ai2's Asta services, which need an Ai2 account. Their messages are sent to Ai2; file contents are not."
      >
        <Ai2Row />
      </SheetSection>
      <SheetSection className="mt-7 first:mt-0"
        title="Choosing a Mini-Me"
        description="When you don't mention a Mini-Me, Typesafe's Jev chooses one. Your message's text, the names of the Conversation's files, and the start of the last few messages and who wrote them are sent to Typesafe; file contents are not."
      >
        <ul className="grid gap-2">
          <KeyRow
            account="typesafe"
            saved={settings.saved_keys.includes("typesafe")}
            hint="Add a key so Mini-Me can choose who answers"
            onChanged={onChanged}
          />
        </ul>
      </SheetSection>
      <SheetSection className="mt-7 first:mt-0"
        title="CIP Dataverse"
        description="CIP's Archivist finds datasets in CIP's Dataverse. Public datasets need no token; add your Dataverse API token to download restricted files you have access to. The token stays on this computer and is sent only to CIP's Dataverse."
      >
        <ul className="grid gap-2">
          <KeyRow
            account="dataverse"
            saved={settings.saved_keys.includes("dataverse")}
            hint="Add a token for restricted datasets"
            onChanged={onChanged}
          />
        </ul>
      </SheetSection>
    </>
  );
}

function Ai2Row() {
  const [status, setStatus] = useState<Ai2Status | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    api.subscribeAi2Status((next) => active && setStatus(next)).catch((e) => {
      setError(errorMessage(e));
    });
    return () => {
      active = false;
    };
  }, []);

  async function run(action: () => Promise<void>) {
    try {
      setError(null);
      await action();
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  const signedIn = status?.state === "signed_in";
  return (
    <AccountCard>
      <ListRow
        className="py-0"
        name="Ai2 account"
        meta={
          signedIn
            ? `Signed in as ${status.email ?? "your Ai2 account"}`
            : status?.state === "pending"
              ? "Waiting for you to confirm the code in your browser"
              : "Sign in to use Researcher and Theorist"
        }
        trailing={
          <>
            <StatusLabel on={signedIn}>{signedIn ? "Signed in" : "Not signed in"}</StatusLabel>
            {signedIn ? (
              <Button variant="secondary" onClick={() => run(api.ai2SignOut)}>
                Sign out
              </Button>
            ) : (
              status?.state !== "pending" && (
                <Button variant="secondary" onClick={() => run(api.ai2StartSignIn)}>
                  Sign in
                </Button>
              )
            )}
          </>
        }
      />
      {status?.state === "pending" && (
        <div className="mt-3 grid gap-1 border-t border-border pt-3">
          <p>
            Confirm the code <strong className="font-mono">{status.user_code}</strong> on the
            Ai2 page that opened in your browser.
          </p>
          <p className="text-meta text-muted-foreground">
            No page? Open {status.verification_uri} and enter the code.
          </p>
        </div>
      )}
      {status?.state === "signed_out" && status.error && (
        <ErrorText className="mt-2">{status.error}</ErrorText>
      )}
      {error && <ErrorText className="mt-2">{error}</ErrorText>}
    </AccountCard>
  );
}

/** A provider or service: whether its key is saved, and a field to add, replace or remove it. */
export function KeyRow({
  account,
  saved,
  hint,
  onChanged,
}: {
  account: KeyAccount;
  saved: boolean;
  hint: string;
  onChanged: () => void;
}) {
  const [editing, setEditing] = useState(false);
  const [key, setKey] = useState("");
  const [error, setError] = useState<string | null>(null);
  const name = providerName(account);

  async function save(event: FormEvent) {
    event.preventDefault();
    try {
      await api.saveApiKey(account, key);
      setKey("");
      setError(null);
      setEditing(false);
      onChanged();
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  async function remove() {
    try {
      await api.removeApiKey(account);
      setError(null);
      setEditing(false);
      onChanged();
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <AccountCard render={<li />}>
      <ListRow
        className="py-0"
        leading={
          <span
            aria-hidden
            className="flex size-9 shrink-0 items-center justify-center rounded-xl bg-muted font-serif text-name font-medium"
          >
            {name[0]}
          </span>
        }
        name={name}
        meta={saved ? "Key saved in your system's keychain" : hint}
        trailing={
          <>
            <StatusLabel on={saved}>{saved ? "Connected" : "Not connected"}</StatusLabel>
            <Button variant="secondary" aria-expanded={editing} onClick={() => setEditing(!editing)}>
              {saved ? "Edit" : "Add key"}
            </Button>
          </>
        }
      />
      {editing && (
        <form className="mt-3 flex gap-2 pl-12" onSubmit={save}>
          <Input
            aria-label={`${name} key`}
            type="password"
            autoComplete="off"
            autoFocus
            value={key}
            onChange={(e) => setKey(e.target.value)}
            placeholder={saved ? `Paste a new ${name} key to replace it` : `Paste your ${name} key`}
          />
          <Button type="submit" disabled={!key.trim()}>
            {saved ? "Replace" : "Save"}
          </Button>
          {saved && (
            <Button type="button" variant="destructive" onClick={remove}>
              Remove
            </Button>
          )}
        </form>
      )}
      {error && <ErrorText className="mt-2 pl-12">{error}</ErrorText>}
    </AccountCard>
  );
}
