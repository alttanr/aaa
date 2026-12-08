# Serein Mods: next steps

Everything in the earlier plan is built and installed (2026-12-06); see README Status.
The installed patch is `patches/0001-serein-mods.patch` (backups in `backups/`).

Known follow-ups from the code review:
- crates/extensions/tests/sdk.rs lists every tweak; it fails until the 8 mod tweaks are added there (tests aren't run by the updater).
- Decor images that failed to download aren't retried until Serein restarts.
- CallTimer duplicates Serein's own elapsed label in some places (voice.rs elapsed_label).
- Remote session log-out was left out on purpose: an MFA challenge would stop Serein's connection.
