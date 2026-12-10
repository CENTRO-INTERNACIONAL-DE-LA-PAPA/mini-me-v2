import type { MiniMeDefinition } from "../../protocol/types";

/** What the main area shows; the Overview, Files, a Conversation and a document need a Project.
 * A Conversation scrolls to `messageId`. An editor opens `id`, copies `from`, or starts anew;
 * a Mini-Me's editor restores an unsaved `draft`, and a Trait opened from it returns to `back`.
 * Elsewhere closing returns to `from` (What's new: else Home); License and Third-party return to
 * Settings → About. A document is drafted from the Conversation `draftFrom`. */
export type View =
  | { kind: "home" }
  | { kind: "overview" }
  | { kind: "files" }
  | { kind: "conversation"; id: string; messageId?: string }
  | { kind: "document"; assetId: string; from: View; draftFrom?: string }
  | { kind: "settings"; page?: SettingsPageId }
  | { kind: "whats-new"; from?: View }
  | { kind: "license" }
  | { kind: "third-party" }
  | { kind: "avatars" }
  | { kind: "components" }
  | { kind: "library"; tab?: LibraryTab }
  | MiniMeView
  | { kind: "trait"; id?: string; from?: string; back?: MiniMeView; savedAt?: number };

export type MiniMeView = {
  kind: "mini-me";
  id?: string;
  from?: string;
  draft?: MiniMeDefinition;
  tab?: string;
  savedAt?: number;
};

export type LibraryTab = "mini-mes" | "traits";

/** A page of Settings; Settings opens at `general` unless a view says otherwise. */
export type SettingsPageId = "general" | "models" | "accounts" | "developer" | "about";
