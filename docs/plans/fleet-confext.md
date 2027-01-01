---
title: "Move fleet policy to Yeet confext channels"
navbar: Fleet confext migration
description: Review the plan to migrate fleet policy to Yeet confext channels and recover from failed updates.
---

# Move fleet policy to Yeet confext channels

Proposed design. Keep the fleet policy renderer. Move packaging, publication,
download and activation to the same interfaces as other configuration extensions.
Start with a separate channel for one disposable node. Leave existing URLs,
enrollment disks and production timers alone until the migration tests pass.

## What works today

- [The fleet builder](../../scripts/build-fleet) validates accounts and renders
  userdb records, home directory rules, reboot policy and extension requests.
  It also builds EROFS, signs a manifest and makes an enrollment disk.
  The [documented Yeet recipe](../fleet/publishing.md) calls that builder.
- The locally inspected Yeet revision `1b148946760a` accepts a
  `confext.build` image in `sysupdate.build` and supports `sysupdate.publish`.
  Its `internal/sysupdate/build.go` emits a transfer, keyring, timer link and
  initial timer drop-in. Omitting `type` stages the image. Only `sysext`
  generates an activation drop-in. Check the selected release before pinning it.
- [Hydaelyn's update template](../../mkosi.extra/usr/lib/systemd/system/yeet-sysupdate@.service)
  verifies a component and stages it under `/var/lib/yeet/<component>`.
  [Timer reconciliation](../fleet/yeet.md) already follows bootstrap links.
  The provisioner accepts pinned confexts and reserves `fleet.raw`.
- Today `hydaelyn-activate-fleet` checks identity and increasing versions,
  creates homes, and queues policy consumers. Boot health and offline enrollment
  inspect the `fleet.raw` symlink. Replacing just the downloader loses these checks.

## Target layout

Use one component per fleet, for example `fleet-xe`. The name binds the
transfer, signed filename and extension release metadata to the same identity.
Use a separate publication prefix during migration. For amd64, expect these
paths relative to the new channel root.

| Artifact | Purpose |
| --- | --- |
| `bootstrap/fleet-xe/amd64/fleet-xe-updates.raw` | Trusted source, key, schedule and activation settings |
| `fleet-xe/amd64/fleet-xe_<version>_amd64.raw` | Versioned configuration |
| `fleet-xe/amd64/SHA256SUMS` and `SHA256SUMS.gpg` | Signed channel manifest |
| `/var/lib/confexts/fleet-xe.raw` | Local link to the selected durable copy |

Allow compatible userdb providers. Reject conflicting identities before
merging. Use trusted publishers because configuration can include privileged
units. Keep the provisioning schema unchanged.

## Implementation sequence

### 1. Prove the build and channel without enabling activation

Use [the reference recipe](../../example/fleet/yeetfile.js) and keep the
legacy builder for comparison. Generate one UTC version with `calver.now()`
or `calver.at(timestamp)`. Use `userdb.build()` to generate a reusable
directory and `file.merge()` to install it. Set extensionRelease on both
images for Hydaelyn, level 1 and system scope.

Build with `confext.build`, then call `sysupdate.build` with the same name,
architecture and UTC version. Reuse the fleet signing fingerprint. Omit
`type` for this test. Publish to an isolated prefix with `sysupdate.publish`.
Compare extracted trees, including UID links, root ownership and mode 0600
on privileged records. Stage two releases, verify public bytes and reject
a bad signature. Confirm retries cannot overwrite an existing version.

### 2. Add generic activation in Hydaelyn, then opt in from Yeet

Ship `/usr/lib/yeet/activate-confext` before publishing bootstraps that use it.
Add `type: "confext"` in Yeet. Generate an instance drop-in with
`ExecStartPost=/usr/lib/yeet/activate-confext %i`. Leave staging-only channels
unchanged. Omit the sysext service-start hook. A confext has no implied daemon.

1. Serialize selection, refresh and rollback across all confext writers.
   Validate the component, resolved staging path, architecture and exact
   filename. Reject older versions and changed bytes at an equal version.
   A repeated successful version is a no-op. Retry incomplete activation.
2. Copy the verified image into a root-owned store outside sysupdate retention.
   Keep the previous good copy. Persist a pending transaction before atomically
   replacing the discovery link. Never link directly to staging.
3. Refresh through the host systemd manager. Verify the expected merge and
   version, then reload units. Run a component-specific validation hook supplied
   by trusted policy. Avoid synchronously starting a unit ordered after the
   calling job. Mark success only after required checks pass.
4. On failure restore the old link, or remove the first selection, refresh
   again and reload units. Fail the job and retain diagnostics. Recover pending
   transactions before the next boot merges confexts. Test power loss at each
   transition. Keep the previous good copy until a later successful activation.

For account policy, check userdb resolution, admin membership, usable SSH keys
and `sshd -t`. Apply the home rules, then queue the existing runtime, extension,
Tailscale and Yeet timer reconciliation jobs. Keep these actions in policy
hooks outside the generic helper. A link rollback cannot undo home creation
or external service changes. Defer those jobs until validation succeeds.

### 3. Make first boot deterministic

Deliver the bootstrap through `confexts` with a SHA-256 pinned in trusted
metadata or on trusted media. An unpinned download would let the server choose
its own verification key. Keep the bootstrap independent of the payload.
Rotate a key or source through a separately authenticated bootstrap replacement.

Set `required: true` on the channel. The bootstrap adds its ensure instance
to `yeet-required.target.requires`. Reload units after provisioning. Start
the target from a host service before SSH. Reuse valid local images.
Check readiness before boot blessing. Report provisioning and readiness
separately to the console and kernel log.

On first-install failure, keep the node unenrolled, report the failed component,
retry and allow console recovery. Never bless a required but unusable account
configuration. Preserve intentional unenrolled boots. Test a real SSH login
before declaring the canary healthy.

### 4. Migrate one node and retain recovery

Preserve directory enrollment for legacy nodes. If PR #14 lands, also
test its direct-file enrollment path before migration.
A raw URL alone cannot specify a trusted channel key and schedule. Provision
the new bootstrap explicitly. For offline media include a verified initial
payload and bootstrap. Use a separately pinned bootstrap key or the
OS fleet keyring to authenticate the bundle. Feed the
payload to the same activation path. Retain legacy media support until tested.

1. Publish equivalent policy at a higher version. Record the old identity,
   version, seed, timer state and active image. Confirm console access.
2. Stage without activation. Compare accounts and permissions. Stop the old
   timer, drain its service and block legacy boot and media writers. Under the activation lock, exchange the old selection
   for the new one with crash recovery. Carry forward the version floor.
3. Verify SSH, reboot offline, rotate a key and verify the new key works and
   the removed key fails. Check policy consumers and a second timer run.
4. To abort, stop the new writer, remove its bootstrap and timer link, restore
   the saved selection, refresh and reconcile timers. Restore
   the old writer only after checking access. After a key revocation, publish
   corrected policy at a higher version instead of restoring revoked access.

Before fleet-wide rollout, test an OS rollback to a release that understands
the new activation state. Keep both OS slots compatible during migration.
Retire the old publisher, seed parser, update units, media checks and reserved
filename only after inventory shows no remaining users. Keep recovery keys
available while any supported disk still needs them.

## Delivery order

1. Add CalVer, file operations, directory merging and userdb generation in separate Yeet worktrees.
2. Add compatible release metadata and test signed staging on both architectures.
3. Ship provisioning messages, transactional activation and required units.
4. Enable explicit confext activation in Yeet after hosts support it.
5. Test [the tutorial](../fleet/custom-fleet.md) and `tests/fleet-yeet`.
6. Exercise offline enrollment, migration, abort and OS rollback in CI.
7. Migrate a disposable canary before any production changes.

## Release gates

- Run provisioner tests and `tests/host` for both layouts. Cover conflicting
  identities, path escapes, bad metadata, wrong signer, replay and concurrent jobs.
- In CI, boot disposable VMs for online, offline, unavailable channel and
  interrupted migration cases. Force merge and validation failures. Vacuum
  staging after three versions and confirm the active and recovery copies work.
- Promote only after a canary passes SSH rotation, policy application, offline
  reboot and recovery. No production publication is part of this plan.
