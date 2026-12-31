---
title: "Debug tools"
navbar: Debug tools
description: Check connectivity, routes, DNS, and sockets.
---

# Debug tools

The optional `debug` system extension supplies `mtr` for per-hop latency and packet loss, plus the BusyBox versions of `ping`, `traceroute`, `nslookup`, and `netstat`.

On a node with the debug transfer definition, install the published extension:

```sh
run0 /usr/lib/systemd/systemd-sysupdate --component=debug update
run0 mkdir -p /var/lib/extensions
run0 ln -sfn /var/lib/hydaelyn/debug-staged/current /var/lib/extensions/debug.raw
run0 systemd-sysext refresh
run0 ping -c 1 127.0.0.1
run0 mtr --report --report-cycles 3 --no-dns 127.0.0.1
```

The link persists across reboots. To update, repeat the sysupdate and refresh commands. To remove the tools, remove the link and refresh again.

To build the image locally, run `scripts/build-debug` inside the release builder. On a compatible Fedora 44 x86-64 builder, install the `mtr` package and set `DEBUG_BUSYBOX` to the path of a static x86-64 BusyBox with all four applets. The image is written to `dist/<version>/debug/`.
