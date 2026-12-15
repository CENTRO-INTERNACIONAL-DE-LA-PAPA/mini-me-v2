# Design

## Context

The ingestion service is the `telemetry` package of mini-me-services, a Neon Function in the
`mini-me-telemetry` project. Its `installation-enroll-ip` change stores, when `POST /v1/enroll`
creates an installation, the request's IP address and the country and city it points to. The
address is the last `X-Forwarded-For` entry, the one Neon's proxy appends, which the service's
rate limiter already reads. The client sends nothing new.

The app tells users that sharing is "anonymous and never linked to your account"
(`src/components/shell/WelcomePanel.tsx`) and shows "Shared anonymously, never linked to your
account" as the connected status (`src/components/settings/AboutPage.tsx`). Both become untrue
once the service change is live.

## Goals / Non-Goals

**Goals:**
- The app's description of sharing matches what the service keeps.
- This repository's copy of the API contract matches the service's.

**Non-Goals:**
- Any change to the Rust core, the sidecar, the event protocol or what the client sends.

## Decisions

These were made by the user:

1. **Only the IP address and the location derived from it.** No identifier for the computer.
2. **Recorded once, at enrollment, in full, with no retention window.** Specified and built in the
   service's change.
3. **Location is the country and city from MaxMind GeoLite2**, looked up inside the service.
4. **The app release and the service deploy go out together.** Older beta installations keep the
   old text until they update; accepted for the beta.
5. **One OpenSpec change per repository**, both named `installation-enroll-ip`, each with its own
   pull request into `dev`.

The UI owns the wording; nothing here has durable state, so the Rust core is untouched.

## Risks / Trade-offs

- [Older app versions keep saying "anonymous" while the service stores addresses] → Accepted for
  the beta (Decision 4); workshop participants are told directly.
- [The two copies of the contract drift] → Task 1.3 copies the service's wording once its change
  settles the stored fields.

## Open Questions

1. **The new wording.** The user writes it. Needed before tasks 1.1 and 1.2.
