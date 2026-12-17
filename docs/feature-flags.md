# Feature flags

A feature flag lets an unfinished feature ship in a normal release, switched off. Testers turn it
on by entering the feature's ID in Settings → Developer → Feature flags, so they can try it without
a special build. Mini-Me Canary lists every flag, switched off.

Flags hide unfinished work; they are not access control. Their IDs are public in the code.

- **Adding one:** a developer declares the flag in the core and tells testers its ID.
- **Using one:** the UI, a Trait's adapter or a built-in Trait or Mini-Me can each check a flag.
  A library entry behind a flag stays hidden until the flag is on.
- **Finishing:** once the feature is done, the flag and its checks are removed.

A flag keeps the same ID across versions; a new ID counts as a new flag.
