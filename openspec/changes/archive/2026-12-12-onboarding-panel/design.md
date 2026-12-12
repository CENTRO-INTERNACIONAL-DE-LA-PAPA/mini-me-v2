# Design

## Context

Settings are stored by the Rust core in `settings.json` (`accounts/settings.rs`); the profile name
in `user-profile.json` (`save_user_name`); the sharing switch in `settings.json`
(`set_share_usage_data`). `App.tsx` already asks the core once at launch whether to open What's
new (`take_whats_new`). The UI has no dialog component; DESIGN.md's direction is floating sheets.
The sharing switch is drawn by `UsageSharingRow` in `settings/AboutPage.tsx`.

## Goals / Non-Goals

**Goals:**
- The core alone decides whether onboarding is due, as it does for What's new.
- The panel reuses the existing name and sharing rules and controls, with no second copy.

**Non-Goals:**
- A step-by-step flow, or any setting beyond the name and the sharing switch.

## Decisions

### 1. One setting, `onboarding_done`
`Settings` gains `onboarding_done: bool`, defaulting to false through serde, so existing settings
files read as not done and their users see the panel once. A new settings file starts with it
false. Alternative rejected: no setting, showing the panel while no name is saved, which shows it
on every launch to a user who never gives a name.

### 2. Two IPC commands
`get_onboarding_due` returns `!onboarding_done`. `finish_onboarding` sets it to true and saves.
"Get started" calls `save_user_name` first and `finish_onboarding` only once the name is accepted,
so a refused name leaves onboarding due.

### 3. The panel is a shadcn Dialog restyled to DESIGN.md
The Dialog is added with the shadcn CLI (Base UI) and restyled as a floating sheet: white,
`rounded-2xl` like the app's sheets, over a dimmed desk. `App.tsx` asks `get_onboarding_due` at
launch and opens it over whatever view is showing. It is modal: the app behind cannot be used
until the panel closes, and Escape and clicks outside are ignored.

Above the title, the sidebar's overlapping avatar stack at 56px, hopping on hover; it moves from
`AppSidebar.tsx` to `minime/AvatarStack.tsx`, taking a size and an overlap, so both use one copy.
Its text: the title "Welcome to Mini-Me" and the line "Mini-Me lets you build mini versions of
yourself that work the way you do. Two quick things before you start."; a
section "What should we call you?" saying the name greets you on Home, marks the files you add,
stays on this computer and is never sent to an AI model; a section "Help improve Mini-Me" saying
sharing shows the team at CIP what works and what doesn't, is anonymous and never linked to your
account, and that conversations started while it is off are never sent; then "You can change
both later in Settings.", a ghost "Skip" and a solid "Get started". Section headings are labels
(`text-ui` 500), not serif, as DESIGN.md asks inside a card.

### 4. The panel's own controls over the existing setters
The panel has its own name field and its own switch, so it can explain each choice in its own
words. They call the same `api.saveUserName` / `refreshUserProfile` and `api.setShareUsageData`
/ `showUsageSharing` as Settings, so the rules and stored values stay in one place. The
connection status line stays in Settings → About only.

## Risks / Trade-offs

- [Existing users see the panel once after updating] → Intended: they also never chose about
  sharing. It costs one click to skip.
- [The panel opens over What's new after an update] → Both are due only once; closing the panel
  shows What's new behind it.
