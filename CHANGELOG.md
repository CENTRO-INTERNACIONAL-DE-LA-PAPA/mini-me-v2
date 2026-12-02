# Mini-Me 0.8.2

## New

- Exploratory Data Analysis and Diagnostic Analytics, with their eight Traits, now ship behind the Experimental Traits feature flag.

## Improved

- The Traits and Workflow tabs now show a short hint on hover, explaining what they contain.
- The Trait editor now shows the adapter that runs a Trait.

## Fixed

- Signing in to Ai2 now works on Windows, where it failed with a system keychain error.
- Mini-Me now reports when a Workflow's final summary is blocked by the model's content filter or comes back empty, instead of ending the reply with nothing.
- On macOS, Mini-Me now asks for Local Network access, so AI models running on your own network can be reached.
- Deleting a document now stops any comment replies still being written about it.
