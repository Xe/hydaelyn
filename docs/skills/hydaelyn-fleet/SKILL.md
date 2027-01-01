---
name: hydaelyn-fleet
description: Create, edit, or check Hydaelyn fleet JSON for SSH access, administrator roles, automatic reboots, and extension selection. Use before a fleet image build or key rotation.
---

# Configure a Hydaelyn fleet

Read [the policy guide](../../fleet/configuration.md).
Use the [repository skill](../hydaelyn-fleet-repo/SKILL.md) to create a channel or configure its signer and CI.

1. Identify the active channel and read its recipe before editing.
   Use `fleet.json` in the fleet repository for Yeet.
   For the Xe homelab, edit [Xe/fleet](https://github.com/Xe/fleet).
   Legacy fleets can use `dist/fleets/<fleet>/users.json` in a Hydaelyn checkout.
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
5. Follow the [local checks](../../fleet/configuration.md#check-the-configuration-locally)
   for the actual recipe. Unset both `PUBLISH` and `FLEET_DESTINATION` for local builds.
   Check for unknown user fields separately. Inspect the generated administrator records.
6. Report the file path, account and policy changes, and check result.
   Flag any K3s role or Tailscale enrollment steps.
   Distinguish local checks from a successful SSH login.

For a configuration-only request, stop before signing, publication, or enrollment.
For a requested release, follow [the channel workflow](../../fleet/publishing.md).
Pushing to `main` on Xe/fleet publishes signed updates automatically.
The old `scripts/publish-xe-fleet` command updates only the legacy channel.
