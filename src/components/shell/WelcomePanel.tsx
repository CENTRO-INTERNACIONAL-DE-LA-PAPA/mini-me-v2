import { useState, type FormEvent } from "react";

import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogTitle,
} from "@/components/ui/dialog";
import { Field, FieldDescription, FieldError, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";

import { api, errorMessage } from "../../api";
import { AvatarStack } from "../minime/AvatarStack";
import { showUsageSharing, useUsageSharing } from "../../hooks/useUsageSharing";
import { refreshUserProfile, useUserProfile } from "../../hooks/useUserProfile";

export function WelcomePanel({ onDone }: { onDone: () => void }) {
  const profile = useUserProfile();
  const sharing = useUsageSharing();
  const [name, setName] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const shown = name ?? profile?.name ?? "";

  async function finish() {
    await api.finishOnboarding();
    onDone();
  }

  async function getStarted(event: FormEvent) {
    event.preventDefault();
    try {
      refreshUserProfile(await api.saveUserName(shown));
      await finish();
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  async function skip() {
    try {
      await finish();
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  async function share(on: boolean) {
    try {
      showUsageSharing(await api.setShareUsageData(on));
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <Dialog open>
      <DialogContent>
        <AvatarStack size={56} overlap="-ml-4" className="mini-me-stack justify-center" />
        <div className="grid gap-2">
          <DialogTitle>Welcome to Mini-Me</DialogTitle>
          <DialogDescription>
            Mini-Me lets you build mini versions of yourself that work the way you do. Two quick
            things before you start.
          </DialogDescription>
        </div>
        <form id="welcome" onSubmit={getStarted}>
          <Field>
            <FieldLabel htmlFor="welcome-name">What should we call you?</FieldLabel>
            <FieldDescription>
              Mini-Me uses your name to greet you on Home and to mark the files you add. It stays
              on this computer and is never sent to an AI model.
            </FieldDescription>
            <Input
              id="welcome-name"
              value={shown}
              onChange={(e) => {
                setName(e.target.value);
                setError(null);
              }}
              placeholder="Your name"
              autoFocus
            />
            {error && <FieldError>{error}</FieldError>}
          </Field>
        </form>
        <Field>
          <FieldLabel htmlFor="welcome-sharing">Help improve Mini-Me</FieldLabel>
          <FieldDescription>
            Sharing the conversations you start, and how their replies performed, shows the team at
            CIP what works and what doesn't, so they can fix problems and make Mini-Me better for
            everyone. What you share is anonymous and never linked to your account. Conversations
            started while sharing is off are never sent.
          </FieldDescription>
          <div className="flex items-center gap-3">
            <Switch
              id="welcome-sharing"
              checked={sharing.share_usage_data}
              onCheckedChange={(on) => void share(on)}
            />
            <span className="text-ui text-foreground">Share usage data with CIP</span>
          </div>
        </Field>
        <DialogFooter className="items-center">
          <p className="mr-auto text-meta text-muted-foreground">
            You can change both later in Settings.
          </p>
          <Button variant="ghost" onClick={() => void skip()}>
            Skip
          </Button>
          <Button type="submit" form="welcome">
            Get started
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
