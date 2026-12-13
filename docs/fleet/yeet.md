# Stage Yeet updates

Hydaelyn ships a service and timer for each Yeet component. A successful run
stages a verified image in `/var/lib/yeet/<component>` and updates `current`.
The fleet selects timers independently of the OS update schedule.

## Install the bootstrap

Obtain `ingressd-updates.raw` through trusted provisioning and authenticate it
before installation. It supplies both the HTTPS source and the public key, so
its own key cannot establish trust in the bootstrap. Run as root on the node.

```sh
install -D -m 0644 ingressd-updates.raw /var/lib/confexts/ingressd-updates.raw
systemd-confext refresh
systemctl daemon-reload
test -s /etc/sysupdate.ingressd.d/10-image.transfer
test -s /etc/yeet/keys/ingressd.gpg
```

Provision each selected node before enabling the timer. Each payload needs a
distinct component name. Keep the OpenPGP key in its bootstrap. Changes to the
signer, URL or transfer policy require another trusted bootstrap rollout.

## Select timers

In the [fleet configuration](publishing.md), add this field alongside `users`.
If you use a bare array, wrap it in an object under `users` first.

```text
"yeet_components": ["ingressd", "edge-proxy.2"]
```

Use unique ASCII names matching `[A-Za-z0-9][A-Za-z0-9.-]*` that fit in a
255-byte service name. Omission or an empty array selects no timers. Publish
a new signed fleet version. Its `/etc/systemd/system/timers.target.wants/`
links persist across reboots. After boot or a live fleet change,
`hydaelyn-fleet-yeet.service` reloads systemd, stops deselected timers and
starts selected ones. Removing a timer leaves any running download and staged
files alone. Manage selection through fleet policy even when /etc is read-only.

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

Deploy and health-check the staged payload separately. The default transfer
keeps two versions. Copy active and rollback images outside staging before
attaching a portable service or activating an extension. Cleanup can break a
symlink into staging. The update service never activates workloads or reboots.
