---
title: "M1 host mount hardening"
navbar: Host mounts
description: Review the proposed mount restrictions and rollout tests.
---

# M1 host mount hardening

See [executable temporary and home directories](executable-mounts.md) for the
current policy. The original M1 results below predate this change.
Xe/hydaelyn owns this work.

## Establish a baseline

Build the unchanged image on a disposable VM. Keep a known-good boot entry,
signed enrollment media and console access. Save these results outside the
guest before you change the mount defaults.

```sh
findmnt -R -o TARGET,SOURCE,FSTYPE,OPTIONS /
systemctl --failed
```

Resolve symlinks, bind mounts and nested filesystems. Compare PID 1 with
service mount namespaces. Inspect executable mappings and trace helper
launches during boot, extension activation and runtime startup.

## Restrict writable data

Apply `noexec,nosuid,nodev` to ordinary writable data where compatible.
Preserve mount options, ownership, labels, sticky bits and data lifetimes.
Keep read-only home paths and device trees intact. Give writable directories
separate mounts only where required.

Use existing mount configuration and VM tests. Keep test probes out of
release images. Do not add a policy format, production scanner, reboot
trigger or unrelated service sandbox changes.

## Prove the boundary

Extend the rollback smoke scenario. Run an ordinary user probe on each
protected path. Require direct execution of a copied ELF with mode 0755
to fail with EACCES. Test executable file mappings independently. Require
success from /usr. Check create, rename and delete. Show that a shell can
still read a script. In a private mount namespace, remove one restriction
and require the checker to fail.

Upgrade a pre-change image. Reboot twice. Compare mount tables
and check login, DNS, persistent journals and extension activation. Stop
on unexplained denials or unexpected execution. Record revisions, build
inputs, image digests, commands, results and recovery evidence in the PR.

## M2 handoff

The baseline at 5e64474988e1739bd1c3deb97ca3b277eb9a9b60 had no failed units.
The fleet stores homes under /var/home. The root contains read-only /home.
Restrict /tmp, /dev/shm, /var/tmp and /var/home first.

| Remaining baseline path | Owner and reason for review |
| --- | --- |
| /var | Hydaelyn and K3s. Inspect extracted helpers under /var/lib/rancher/k3s/data/*/bin and nested runtime mounts. |
| /run | systemd and Hydaelyn. Classify early boot, extension staging and runtime sockets before broad changes. |
| /run/user/0 and /run/user/21000 | systemd-logind. Check each user runtime mount separately. |
| Private /tmp | systemd-resolved, dbus-broker and systemd-timesyncd mount separate mode 0700 tmpfs instances. They remain executable. Review service sandbox changes separately. |
| /run/systemd | resolved owns resolve, networkd owns netif, and timesyncd owns timesync. Logind owns inhibit, seats, sessions, shutdown and users. |
| /dev and /dev/hugepages | systemd and kernel device management. Preserve devices and huge page consumers. |
| /boot and /proc/sys/fs/binfmt_misc | systemd automount triggers. Inspect the backing mounts after activation. |

Keep [the staged /var patch](m2-var.patch) out of production. M2 must
move matching server and agent helpers into the K3s extension. Require
zero helper launches from writable state and failure on a missing or
mismatched bundle even with cached helpers. Test clean startup, restart,
upgrade, scheduling, networking, DNS, storage and pod replacement on a
canary with the patch. Inspect container root mounts separately.

## Recover

Connect to the VM serial socket in the active smoke directory with
`socat -,raw,echo=0 UNIX-CONNECT:mkosi.work/vms.XXXXXXXX/console.1`.
Replace the sample directory with the running VM directory.
Select the previous image in systemd-boot. Restore saved persistent mount
overrides from recovery media if necessary. Preserve fleet credentials
and workload state. Reboot and compare effective flags with the baseline.
Fix the affected service dependency before retrying.

## Historical M1 evidence

The disposable smoke images used Arch snapshot 2026/12/16 on x86-64.
The baseline used the unchanged revision above. The candidate added the
fstab changes and test probe. The SHA-256 digests cover the QCOW2 files.

| Image | SHA-256 |
| --- | --- |
| v2000.01.01 | `4b9d2dcc1eff9341045f61dd3efd1673dc082756ed617753db8b8b1638f4ad83` |
| v2000.01.01.0023 | `db7f9535cc9d2cfc218d15056607805b9b94a692896d7a37e574fb0e36dca1b4` |

The new flags matched on a fresh install and after the signed upgrade.
The unprivileged probes passed on the first upgraded boot and two reboots.
The previous boot entry restored all seven original mount flag sets.
There were no persistent overrides to restore in this fixture.

To test the current mount policy with disposable credentials, run these commands
in the builder. The fixture uses the hardened M1 fstab for the first image.
Keep a separate pre-change build for full release qualification.

```sh
tests/host
tests/build-smoke-fixtures mkosi.work/m1-smoke
tests/vm-smoke mkosi.work/m1-smoke rollback
```

Inspect `mkosi.work/mounts-rollback/` for per-boot flags, namespace tables
and mappings. The K3s scenario collects separate evidence. A process
snapshot alone cannot rule out short-lived helpers.
