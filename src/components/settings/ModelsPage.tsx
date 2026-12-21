import { Hint } from "../shell/Hint";
import { PageTitle, SheetSection } from "../shell/Sheet";

import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";

import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";

import { FlaskConicalIcon } from "lucide-react";
import { ModelPicker, useModelList } from "./ModelPicker";
import { useState, type FormEvent } from "react";

import { api, errorMessage } from "../../api";

import type { AiSettings, ApiFormat, ProviderId } from "../../protocol/types";

import { sendsUnencrypted } from "./endpoint";

import { accountName, KeyRow } from "./AccountsPage";
import { SettingRow } from "./SettingRows";

const API_FORMATS: { id: ApiFormat; name: string }[] = [
  { id: "openai", name: "OpenAI-compatible" },
  { id: "anthropic", name: "Anthropic-compatible" },
];

export function ModelsPage({
  settings,
  onChanged,
}: {
  settings: AiSettings;
  onChanged: () => void;
}) {
  return (
    <>
      <PageTitle
        className="mb-7"
        title="Models & keys"
        description="Mini-Mes call the AI model you choose here, with your own key. Keys are kept in your system's keychain and are only sent to their provider."
      />
      <SheetSection className="mt-7 first:mt-0" title="Providers">
        <ul className="grid gap-2">
          {settings.providers.map((provider) => (
            <KeyRow
              key={provider.id}
              account={provider.id}
              name={provider.name}
              saved={settings.saved_keys.includes(provider.id)}
              hint={
                provider.id === "custom"
                  ? "Add an API key if your endpoint needs one"
                  : `Add an API key to use ${provider.name} models`
              }
              onChanged={onChanged}
            />
          ))}
        </ul>
      </SheetSection>
      <SheetSection className="mt-7 first:mt-0" title="Defaults">
        <ModelRow settings={settings} onSaved={onChanged} />
      </SheetSection>
    </>
  );
}

function ModelRow({ settings, onSaved }: { settings: AiSettings; onSaved: () => void }) {
  const [provider, setProvider] = useState<ProviderId>(settings.provider);
  const [model, setModel] = useState(settings.model);
  const [endpoint, setEndpoint] = useState(settings.custom.endpoint);
  const [apiFormat, setApiFormat] = useState<ApiFormat>(settings.custom.api_format);
  const [status, setStatus] = useState<string | null>(null);
  const [testing, setTesting] = useState(false);
  /** How testing the model went, shown in a popover over its button; null while closed. */
  const [tested, setTested] = useState<string | null>(null);
  const custom = { endpoint, api_format: apiFormat };
  const { models, error: listError } = useModelList(
    provider,
    endpoint,
    apiFormat,
    settings.saved_keys.includes(provider),
  );
  const changed =
    provider !== settings.provider ||
    model.trim() !== settings.model ||
    endpoint.trim() !== settings.custom.endpoint ||
    apiFormat !== settings.custom.api_format;

  /** Tests the model in the fields, saved or not, and says how it went. */
  async function testModel() {
    setTesting(true);
    setTested(
      provider === "custom"
        ? "Testing the model… A local server may take a few minutes to load it."
        : "Testing the model…",
    );
    try {
      await api.testModel(provider, model, custom);
      setTested("This model works with Mini-Me.");
    } catch (e) {
      setTested(errorMessage(e));
    } finally {
      setTesting(false);
    }
  }

  async function save(event: FormEvent) {
    event.preventDefault();
    try {
      await api.setAiModel(provider, model, custom);
      const unlisted =
        provider === "custom" && models?.length && !models.some((m) => m.id === model.trim());
      setStatus(
        unlisted
          ? `Saved. The server doesn't list ${model.trim()}; Test model can check it.`
          : "Saved.",
      );
      onSaved();
    } catch (e) {
      setStatus(errorMessage(e));
    }
  }

  return (
    <form onSubmit={save}>
      <SettingRow
        label="AI model"
        htmlFor="model"
        description={
          <>
            Used by every Mini-Me that calls an AI model, such as Scribe. Type the model ID exactly
            as the provider lists it.
          </>
        }
        status={status ?? (listError && `Couldn't load the models. ${listError}`)}
      >
        <Select
          value={provider}
          onValueChange={(value) => {
            setProvider(value as ProviderId);
            setModel(value === settings.provider ? settings.model : "");
            setStatus(null);
          }}
        >
          <SelectTrigger aria-label="Provider" className="w-36">
            <SelectValue>{(value: ProviderId) => accountName(settings, value)}</SelectValue>
          </SelectTrigger>
          <SelectContent>
            {settings.providers.map((p) => (
              <SelectItem key={p.id} value={p.id}>
                {p.name}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <ModelPicker
          id="model"
          custom={provider === "custom"}
          models={models}
          error={listError}
          value={model}
          onChange={(next) => {
            setModel(next);
            setStatus(null);
          }}
        />
        <div className="flex items-center gap-2">
          <Button type="submit" disabled={!changed}>
            Save
          </Button>
          <Popover open={tested !== null} onOpenChange={(open) => !open && setTested(null)}>
            <Hint label="Test model" disabled>
              <PopoverTrigger
                render={
                  <Button
                    type="button"
                    variant="secondary"
                    size="icon"
                    aria-label="Test model"
                    disabled={testing || !model.trim()}
                  />
                }
                onClick={testModel}
              >
                <FlaskConicalIcon />
              </PopoverTrigger>
            </Hint>
            <PopoverContent align="end">
              <p>{tested}</p>
            </PopoverContent>
          </Popover>
        </div>
      </SettingRow>
      {provider === "custom" && (
        <SettingRow
          label="Custom endpoint"
          htmlFor="endpoint"
          description={
            <>
              The address of a server that speaks the OpenAI or Anthropic API, such as LM Studio,
              Ollama or vLLM.
            </>
          }
          status={
            sendsUnencrypted(endpoint) && (
              <>
                This address is not on this computer and does not use https, so the key and your
                messages are sent unencrypted.
              </>
            )
          }
        >
          <Select
            value={apiFormat}
            onValueChange={(value) => {
              setApiFormat(value as ApiFormat);
              setStatus(null);
            }}
          >
            <SelectTrigger aria-label="API format" className="w-48">
              <SelectValue>
                {(value: ApiFormat) => API_FORMATS.find((f) => f.id === value)?.name}
              </SelectValue>
            </SelectTrigger>
            <SelectContent>
              {API_FORMATS.map((f) => (
                <SelectItem key={f.id} value={f.id}>
                  {f.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Input
            id="endpoint"
            className="w-64"
            value={endpoint}
            onChange={(e) => {
              setEndpoint(e.target.value);
              setStatus(null);
            }}
            placeholder="http://localhost:1234/v1"
            spellCheck={false}
          />
        </SettingRow>
      )}
    </form>
  );
}
