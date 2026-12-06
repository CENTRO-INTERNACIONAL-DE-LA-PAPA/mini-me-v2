import { useEffect } from "react";

import { PageTitle } from "../shell/Sheet";

import { Button } from "@/components/ui/button";

import { appLabel } from "@/lib/format";

import { getName, getVersion } from "@tauri-apps/api/app";
import { api } from "../../api";
import { useLoad } from "../../hooks/useLoad";
import ai2Logo from "../../assets/logos/ai2-logo.png";
import cipLogo from "../../assets/logos/cip-logo.png";

import { openLink } from "../interactive/links";

import { refreshDeveloperMode, useDeveloperMode } from "../../hooks/useDeveloperMode";
import { reloadUsageSharing, showUsageSharing, useUsageSharing } from "../../hooks/useUsageSharing";

import { SettingRow, SwitchRow } from "./SettingRows";

const REPOSITORY_URL = "https://github.com/CENTRO-INTERNACIONAL-DE-LA-PAPA/mini-me-v2";

/**
 * Why registering has not succeeded. Mini-Me keeps trying, so these say what the person can do
 * about it rather than reporting an error: without them "waiting to register" is all they ever
 * see, and a keychain that refuses looks exactly like a registration about to succeed.
 */
const TROUBLE: Record<string, string | undefined> = {
  keychain:
    "Mini-Me could not use this computer's keychain, so it has nowhere to keep what it needs to register. Nothing is shared until it can.",
  insecure:
    "The address Mini-Me was given for CIP is not encrypted, so nothing is sent to it.",
  unconfigured: "This build of Mini-Me has nowhere to share to, so nothing is sent.",
  offline: "CIP could not be reached. Mini-Me keeps trying; nothing is sent until it registers.",
  unwritable:
    "Mini-Me could not save what it needs to register. Nothing is shared until its settings can be written.",
  unanswerable:
    "CIP answered in a way this version of Mini-Me does not understand. Nothing is shared; a newer version may be needed.",
};

export function AboutPage({
  onOpenWhatsNew,
  onOpenLicense,
  onOpenThirdParty,
}: {
  onOpenWhatsNew: () => void;
  onOpenLicense: () => void;
  onOpenThirdParty: () => void;
}) {
  return (
    <>
      <PageTitle className="mb-7" title="About" description="What Mini-Me is, who makes it, and which version is running." />
      <div className="grid gap-3 text-body text-foreground">
        <p>
          Mini-Me is a local-first research tool for scientists at the International Potato
          Center. Instead of asking you to adopt a new way of working, it lets you build
          Mini-Mes: small versions of yourself that carry out research the way you already
          would, from ideas and hypothesis validation to experiments and results.
        </p>
      </div>
      <div className="mt-6">
        <AboutRow onOpenWhatsNew={onOpenWhatsNew} />
        <SettingRow label="GitHub Repository">
          <span className="text-ui text-muted-foreground tabular-nums">
            {/* The webview opens no new windows; the link opens in the system's browser. */}
            <a
              href={REPOSITORY_URL}
              onClick={(event) => {
                event.preventDefault();
                openLink(REPOSITORY_URL);
              }}
            >
              CENTRO-INTERNACIONAL-DE-LA-PAPA/mini-me-v2
            </a>
          </span>
        </SettingRow>
        <SettingRow
          label="License"
          description="The GNU General Public License, version 3 or later."
        >
          <Button variant="secondary" onClick={onOpenLicense}>
            Show
          </Button>
        </SettingRow>
        <SettingRow
          label="Third-party Software"
          description="The software Mini-Me is built with, and its licenses."
        >
          <Button variant="secondary" onClick={onOpenThirdParty}>
            Show
          </Button>
        </SettingRow>
        <UsageSharingRows />
        <DeveloperModeRow />
      </div>
      <Collaboration />
    </>
  );
}

/** The two sharing switches and, under them, what sharing is currently doing. */
function UsageSharingRows() {
  const sharing = useUsageSharing();
  // Sharing can stop without anyone touching a switch: the service reports a revocation to a
  // drain running in the background, and only the core hears it.
  useEffect(reloadUsageSharing, []);
  const sharingSomething = sharing.share_usage_metrics || sharing.share_conversation_history;
  const status = sharing.unavailable
    ? "Sharing is unavailable for this installation. Turning either switch on shares nothing."
    : !sharingSomething
      ? "Nothing is shared."
      : (TROUBLE[sharing.trouble ?? "none"] ??
        (sharing.identity
          ? "Shared anonymously, under an identity of its own that is not your account."
          : "Waiting to register with CIP; nothing is sent until it has."));

  return (
    <>
      <SwitchRow
        id="share-usage-metrics"
        label="Share usage metrics"
        description={
          <>
            Sends CIP how long replies take, how many tokens they use, and which errors
            happen. Never a Conversation's title or a message's text.
          </>
        }
        checked={sharing.share_usage_metrics}
        onChange={async (checked) => showUsageSharing(await api.setShareUsageMetrics(checked))}
      />
      <SwitchRow
        id="share-conversation-history"
        label="Share conversation history"
        description={
          <>
            Also sends the titles of your Conversations and the text of their messages, so CIP
            can see what Mini-Me is being asked to do.
          </>
        }
        checked={sharing.share_conversation_history}
        onChange={async (checked) =>
          showUsageSharing(await api.setShareConversationHistory(checked))
        }
      />
      <SettingRow label="Sharing" description={status}>
        <span />
      </SettingRow>
    </>
  );
}

function DeveloperModeRow() {
  const developer = useDeveloperMode();
  return (
    <SwitchRow
      id="developer-mode"
      label="Developer mode"
      description={
        <>
          Shows the Developer page, and the right-click menu with Inspect.
          Inspect follows this switch from the next time Mini-Me starts.
        </>
      }
      checked={developer}
      onChange={async (checked) => {
        await api.setDeveloperMode(checked);
        refreshDeveloperMode(checked);
      }}
    />
  );
}

/** The logos of the two institutions that make Mini-Me. */
function Collaboration() {
  return (
    <figure className="flex flex-col items-center gap-4 py-8">
      <div className="flex items-center gap-6">
        <img src={cipLogo} alt="International Potato Center (CIP) and CGIAR" className="h-10 w-auto" />
        <span aria-hidden className="text-heading text-muted-foreground">
          ×
        </span>
        <img src={ai2Logo} alt="Ai2" className="h-10 w-auto" />
      </div>
      <figcaption className="text-meta text-muted-foreground">
        A collaboration between the International Potato Center (CIP) and The Allen Institute for Artificial Intelligence (Ai2).
      </figcaption>
    </figure>
  );
}

function AboutRow({ onOpenWhatsNew }: { onOpenWhatsNew: () => void }) {
  const { value: about } = useLoad(
    () =>
      Promise.all([getName(), getVersion()]).then(([name, version]) =>
        appLabel(name, version),
      ),
    [],
  );

  return (
    <SettingRow label="Version">
      <span className="text-ui text-muted-foreground tabular-nums">{about ?? "…"}</span>
      <Button variant="secondary" onClick={onOpenWhatsNew}>
        What's new
      </Button>
    </SettingRow>
  );
}
