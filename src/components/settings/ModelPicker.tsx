import { Autocomplete, AutocompleteInput, AutocompleteItem } from "@/components/ui/autocomplete";
import {
  Combobox,
  ComboboxContent,
  ComboboxEmpty,
  ComboboxInput,
  ComboboxItem,
  ComboboxList,
} from "@/components/ui/combobox";
import { useEffect, useState } from "react";
import { api, errorMessage } from "../../api";
import type { ApiFormat, ModelInfo, ProviderId } from "../../protocol/types";

const RELOAD_DELAY_MS = 400;

function matches(model: ModelInfo, query: string): boolean {
  const q = query.trim().toLowerCase();
  return !q || model.id.toLowerCase().includes(q) || model.name.toLowerCase().includes(q);
}

function ModelLabel({ model }: { model: ModelInfo }) {
  return (
    <span className="grid">
      <span>{model.name}</span>
      {model.name !== model.id && (
        <span className="text-meta text-muted-foreground">{model.id}</span>
      )}
    </span>
  );
}

export function useModelList(
  provider: ProviderId,
  endpoint: string,
  apiFormat: ApiFormat,
  hasKey: boolean,
): { models: ModelInfo[] | null; error: string | null } {
  const [models, setModels] = useState<ModelInfo[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    setModels(null);
    setError(null);
    const timer = setTimeout(() => {
      api
        .listModels(provider, { endpoint, api_format: apiFormat })
        .then((listed) => active && setModels(listed))
        .catch((e) => {
          if (!active) return;
          setModels([]);
          setError(errorMessage(e));
        });
    }, RELOAD_DELAY_MS);
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [provider, endpoint, apiFormat, hasKey]);

  return { models, error };
}

export function ModelPicker({
  id,
  custom,
  models,
  error,
  value,
  onChange,
}: {
  id: string;
  custom: boolean;
  models: ModelInfo[] | null;
  error: string | null;
  value: string;
  onChange: (model: string) => void;
}) {
  const listed = models ?? [];
  const empty = models === null ? "Loading models…" : error ? null : "No model matches.";

  if (custom) {
    return (
      <Autocomplete
        items={listed}
        value={value}
        onValueChange={onChange}
        itemToStringValue={(model: ModelInfo) => model.id}
        filter={matches}
      >
        <AutocompleteInput id={id} className="w-56" placeholder="Model ID" spellCheck={false} />
        <ComboboxContent>
          {empty && <ComboboxEmpty>{empty}</ComboboxEmpty>}
          <ComboboxList>
            {(model: ModelInfo) => (
              <AutocompleteItem key={model.id} value={model}>
                <ModelLabel model={model} />
              </AutocompleteItem>
            )}
          </ComboboxList>
        </ComboboxContent>
      </Autocomplete>
    );
  }

  const saved = value && !listed.some((m) => m.id === value) ? [{ id: value, name: value }] : [];
  const items = [...saved, ...listed];
  return (
    <Combobox
      items={items}
      value={items.find((m) => m.id === value) ?? null}
      onValueChange={(model: ModelInfo | null) => model && onChange(model.id)}
      itemToStringLabel={(model: ModelInfo) => model.id}
      filter={matches}
    >
      <ComboboxInput id={id} className="w-56" placeholder="Choose a model" spellCheck={false} />
      <ComboboxContent>
        <ComboboxEmpty>{empty ?? error}</ComboboxEmpty>
        <ComboboxList>
          {(model: ModelInfo) => (
            <ComboboxItem key={model.id} value={model}>
              <ModelLabel model={model} />
            </ComboboxItem>
          )}
        </ComboboxList>
      </ComboboxContent>
    </Combobox>
  );
}
