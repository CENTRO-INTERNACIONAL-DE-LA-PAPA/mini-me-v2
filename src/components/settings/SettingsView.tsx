import {
  InfoIcon,
  KeyRoundIcon,
  SlidersHorizontalIcon,
  UserRoundIcon,
  WrenchIcon,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";

import { api, errorMessage } from "../../api";

import type { AiSettings } from "../../protocol/types";

import { SectionPage, type Section } from "../shell/SectionPage";
import type { SettingsPageId } from "../shell/view";
import { useDeveloperMode } from "../../hooks/useDeveloperMode";

import { ErrorText } from "../shell/ErrorText";

import { AboutPage } from "./AboutPage";
import { AccountsPage } from "./AccountsPage";
import { DeveloperPage } from "./DeveloperPage";
import { GeneralPage } from "./GeneralPage";
import { ModelsPage } from "./ModelsPage";

type Page = SettingsPageId;

const PAGES: Section<Page>[] = [
  { id: "general", name: "General", icon: SlidersHorizontalIcon },
  { id: "models", name: "Models & keys", icon: KeyRoundIcon },
  { id: "accounts", name: "Accounts", icon: UserRoundIcon },
  { id: "developer", name: "Developer", icon: WrenchIcon },
  { id: "about", name: "About", icon: InfoIcon },
];

/** Settings, opening at `initialPage`; the Developer page can clear `projectId`'s debug records. */
export function SettingsView({
  onOpenAvatars,
  onOpenComponents,
  onOpenWhatsNew,
  onOpenLicense,
  onOpenThirdParty,
  initialPage = "general",
  projectId,
}: {
  onOpenAvatars: () => void;
  onOpenComponents: () => void;
  onOpenWhatsNew: () => void;
  onOpenLicense: () => void;
  onOpenThirdParty: () => void;
  initialPage?: Page;
  projectId?: string;
}) {
  const [page, setPage] = useState<Page>(initialPage);
  const developer = useDeveloperMode();
  // The Developer page is listed only while Developer mode is on.
  const pages = developer ? PAGES : PAGES.filter((section) => section.id !== "developer");
  const shown = pages.some((section) => section.id === page) ? page : "general";
  const [settings, setSettings] = useState<AiSettings | null>(null);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      setSettings(await api.getAiSettings());
    } catch (e) {
      setError(errorMessage(e));
    }
  }, []);

  useEffect(() => {
    refresh();
  }, [refresh]);

  return (
    <SectionPage
      title="Settings"
      sections={pages}
      active={shown}
      onSelect={setPage}
    >
      <div className="min-w-0">
        {error && <ErrorText className="mb-4">{error}</ErrorText>}
        {shown === "general" && <GeneralPage />}
        {settings && shown === "models" && <ModelsPage settings={settings} onChanged={refresh} />}
        {settings && shown === "accounts" && (
          <AccountsPage settings={settings} onChanged={refresh} />
        )}
        {settings && shown === "developer" && (
          <DeveloperPage
            settings={settings}
            onChanged={refresh}
            onOpenAvatars={onOpenAvatars}
            onOpenComponents={onOpenComponents}
            projectId={projectId}
          />
        )}
        {shown === "about" && (
          <AboutPage
            onOpenWhatsNew={onOpenWhatsNew}
            onOpenLicense={onOpenLicense}
            onOpenThirdParty={onOpenThirdParty}
          />
        )}
      </div>
    </SectionPage>
  );
}
