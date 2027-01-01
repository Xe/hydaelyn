---
name: hydaelyn-fleet
description: Create, edit, or check Hydaelyn fleet JSON for SSH access, administrator roles, automatic reboots, and extension selection. Use before a fleet image build or key rotation.
---

# Configure a Hydaelyn fleet

Work from a Hydaelyn checkout. Read [the fleet guide](../../fleet/configuration.md)
and inspect `scripts/build-fleet` and `scripts/fleet_input.py` for the current rules.

For a Yeet channel, follow [the custom fleet guide](../../fleet/custom-fleet.md).
Use Yeet v0.16.0. Leave FLEET_DESTINATION unset for a local build.

1. Identify the fleet name and configuration path. For a new fleet, default to
   `dist/fleets/<fleet>/users.json`. Read any existing file before edits.
2. Identify the account names, UIDs, administrator roles, and public key sources.
   Ask for missing access decisions. Never request private keys.
   Compare public key fingerprints with the supplied identities.
3. For a new fleet, use the object format from the guide.
   Default to `automatic_reboots: false` and `extensions: []`.
   Preserve existing policy and UID assignments on edits.
   For an array input, wrap it in `users` only for a policy change.
4. Keep at least one administrator with a usable key.
   Explain that administrators have passwordless root access.
   For routine key rotation, retain the old key until a fresh login succeeds with the new key.
5. Run the [local check](../../fleet/configuration.md#check-the-configuration-locally)
   with the actual file path. Review the field names separately.
   The builder ignores unknown fields inside user records.
6. Report the file path, account and policy changes, and check result.
   Flag any K3s role or Tailscale enrollment steps.
   Distinguish local checks from a successful SSH login.

For a configuration-only request, stop before signing, publication, or enrollment.
For a requested release, follow [publishing](../../fleet/publishing.md) with the
actual configuration path and fleet name. Use the Xe publisher only for the Xe fleet.
