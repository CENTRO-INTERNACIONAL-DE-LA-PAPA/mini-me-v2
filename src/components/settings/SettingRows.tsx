import {
  Field,
  FieldContent,
  FieldDescription,
  FieldError,
  FieldLabel,
} from "@/components/ui/field";

import { Card } from "@/components/ui/card";

import { Switch } from "@/components/ui/switch";

import { useState, type ReactElement, type ReactNode } from "react";

import { errorMessage } from "../../api";

import { StatusDot } from "../shell/StatusDot";

/** One setting: its name and what it does on the left, its control on the right; `status`
 * reports the outcome of its last action, such as "Saved". */
export function SettingRow({
  label,
  htmlFor,
  description,
  status,
  error,
  children,
}: {
  label: string;
  htmlFor?: string;
  description?: ReactNode;
  status?: ReactNode;
  error?: ReactNode;
  children: ReactNode;
}) {
  return (
    <Field orientation="horizontal" className="border-b border-border py-4">
      <FieldContent>
        <FieldLabel htmlFor={htmlFor}>{label}</FieldLabel>
        {description && <FieldDescription>{description}</FieldDescription>}
        {status && <FieldDescription className="text-ink-2">{status}</FieldDescription>}
        {error && <FieldError>{error}</FieldError>}
      </FieldContent>
      <div className="flex shrink-0 flex-wrap items-center justify-end gap-2">{children}</div>
    </Field>
  );
}

/** Shows why its last change failed, or else `error`. */
export function SwitchRow({
  id,
  label,
  description,
  status,
  checked,
  disabled,
  error,
  onChange,
}: {
  id: string;
  label: string;
  description: ReactNode;
  status?: ReactNode;
  checked: boolean;
  disabled?: boolean;
  error?: string | null;
  onChange: (checked: boolean) => Promise<void>;
}) {
  const [failed, setFailed] = useState<string | null>(null);

  async function change(checked: boolean) {
    try {
      setFailed(null);
      await onChange(checked);
    } catch (e) {
      setFailed(errorMessage(e));
    }
  }

  return (
    <SettingRow
      label={label}
      htmlFor={id}
      description={description}
      status={status}
      error={failed ?? error}
    >
      <Switch
        id={id}
        checked={checked}
        disabled={disabled}
        onCheckedChange={(next) => void change(next)}
      />
    </SettingRow>
  );
}

/** An account or key's card, outlined on white so the well-filled controls inside stand out. */
export function AccountCard({ render, children }: { render?: ReactElement; children: ReactNode }) {
  return (
    <Card render={render} variant="outline" size="sm" className="gap-0">
      {children}
    </Card>
  );
}

/** A green or grey dot with its label, for whether something is set up. */
export function StatusLabel({ on, children }: { on: boolean; children: ReactNode }) {
  return (
    <span className="flex items-center gap-2 text-meta text-ink-2">
      <StatusDot className={on ? "bg-success" : undefined} />
      {children}
    </span>
  );
}
