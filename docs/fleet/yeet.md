---
title: "Stage Yeet updates"
navbar: Yeet updates
description: Install bootstrap images and enable automatic component updates.
---

# Stage Yeet updates

For a new fleet, [build a fleet confext](custom-fleet.md).
For a node with `fleet.raw`, use [the migration command](enrollment.md#migrate-a-legacy-fleet).
The manual bootstrap example below uses a separate component, `ingressd`.

Hydaelyn ships a service and timer for each Yeet component. A successful run
stages a verified image in `/var/lib/yeet/<component>` and updates `current`.
Each trusted bootstrap enables its own timer independently of the OS update
schedule. Fleet provisioning chooses which bootstrap images to deliver.

## Install the bootstrap

Obtain `ingressd-updates.raw` through trusted provisioning and authenticate it
before installation. It supplies both the HTTPS source and the public key, so
its own key cannot establish trust in the bootstrap. Run as root on the node.

```sh
install -D -m 0644 ingressd-updates.raw /var/lib/confexts/ingressd-updates.raw
systemd-confext refresh
systemctl start hydaelyn-yeet-timers.service
test -s /etc/sysupdate.ingressd.d/10-image.transfer
test -s /etc/yeet/keys/ingressd.gpg
```

## How enablement works

The bootstrap must contain this symlink alongside its transfer and public key.

```text
/etc/systemd/system/timers.target.wants/yeet-sysupdate@ingressd.timer -> /usr/lib/systemd/system/yeet-sysupdate@.timer
```

Check the bootstrap before deployment. Older Yeet builds that omit the link
require a rebuilt bootstrap for automatic scheduling. A transfer alone never
enables a timer. Each payload needs a distinct component name. Keep its key
in the bootstrap. Roll out a new trusted bootstrap for signer or URL changes.

At boot and after Hydaelyn applies a fleet update, `hydaelyn-yeet-timers.service`
reloads systemd, stops timers whose links disappeared and starts linked timers.
This covers links merged after systemd queued the initial boot jobs. For a
standalone install, replacement or removal, run the refresh and service start
above after changing the images in `/var/lib/confexts`. No writes to merged
`/etc` are needed. Removing a bootstrap leaves in-flight jobs and staged files
alone. The fleet migration command stops the legacy updater.

## Check an update

```sh
systemctl list-timers 'yeet-sysupdate@*'
systemctl is-enabled yeet-sysupdate@ingressd.timer
systemctl start yeet-sysupdate@ingressd.service
journalctl -u yeet-sysupdate@ingressd.service
readlink -e /var/lib/yeet/ingressd/current
```

Use the service for manual runs so concurrent starts share one job. The hourly
timer adds up to 15 minutes of jitter and catches up after downtime. Missing or
empty bootstrap files fail the start. Check the journal for download or
verification failures. The timer retries on its next firing. For slow channels,
ship a fleet service drop-in overriding `TimeoutStartSec=30min`.

Without an activation drop-in, the service only stages the payload. The default transfer
keeps two versions. Copy active and rollback images outside staging before
attaching a portable service or activating an extension. Cleanup can break a
symlink into staging. An activation drop-in can install the image after the download.

## Check a fleet confext

With `FLEET_ACTIVATE=yes`, the example recipe adds an activation drop-in and a required component.
Hydaelyn waits for the initial fleet before it starts SSH.
For a manual update, replace `fleet-example` with your component.

```sh
run0 systemctl start yeet-sysupdate@fleet-example.service
systemd-confext status
systemctl is-active yeet-sysupdate@fleet-example.timer
run0 readlink -e /var/lib/confexts/fleet-example.raw
```

The merged list must include `fleet-example` and `fleet-example-updates`.
The active image lives under `/var/lib/hydaelyn/confexts/fleet-example/images/`.
The staging link `current` can point to a newer download that failed activation.
Keep the console open until a new SSH login succeeds.

## Activate a system extension after staging

First deploy a Hydaelyn image that includes `/usr/lib/yeet/activate-sysext`.
For a system extension that supplies files under `/usr`, include this drop-in
in the trusted bootstrap or fleet confext. Use a unique component name that
matches the image's `extension-release.<component>` file.

`/etc/systemd/system/yeet-sysupdate@ingressd.service.d/activation.conf`

```ini
[Service]
ExecStartPost=/usr/lib/yeet/activate-sysext %i
```

After you apply the confext and reload systemd, run these checks as root.

```sh
systemctl start yeet-sysupdate@ingressd.service
systemd-sysext status
grep -Fx ingressd /usr/.systemd-sysext/extensions
```

The helper copies the staged image to `/var/lib/extensions/ingressd.raw`
with an atomic rename. It keeps the previous image as `ingressd.raw.previous`.
Reserve both paths for Yeet. The helper refuses to replace a symlink.
It skips the refresh if the same image is already merged.

If refresh fails, the extension is missing from the merged list, or systemd
cannot reload its units, the helper restores the previous image and refreshes
again. On first install it removes the failed image. Check the update service
journal if rollback fails. The staged image remains available for the next run.

Configure, restart and health-check the daemon separately. Removing the
drop-in stops future activations and leaves the installed image in place.
