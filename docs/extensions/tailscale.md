---
title: "Install and update Tailscale"
navbar: Tailscale
description: Install Tailscale, join a tailnet, and update the extension.
---

# Install and update Tailscale

On a Hydaelyn node built with the Tailscale transfer definition, download the
signed extension, activate it, and follow the login URL to join your tailnet.

```sh
run0 /usr/lib/systemd/systemd-sysupdate --component=tailscale update
run0 ln -sfn /var/lib/hydaelyn/tailscale-staged/current /var/lib/extensions/tailscale.raw
run0 systemd-sysext refresh
systemctl daemon-reload
systemctl start tailscaled
run0 tailscale up
tailscale status
```

Hydaelyn starts the installed daemon on subsequent boots. Its identity and
preferences persist in `/var/lib/tailscale`. To update, run the sysupdate
command again and reboot. Use a console or an independent SSH connection if
you need to restart Tailscale during maintenance.

To build the x86-64 extension locally, run `scripts/build-tailscale [VERSION]`.
The script writes the image to `dist/VERSION/tailscale/tailscale_VERSION.raw`.
Full releases include the extension. Select `tailscale` in the release workflow
to publish only this component.
