---
title: "Eulogia"
navbar: Eulogia
description: Run gvx containers as systemd services with HCL.
---

# Eulogia

Eulogia runs gvx containers as systemd services on Hydaelyn.

Install the [gvx extension](runtimes.md) on a Hydaelyn base image that includes
`/usr/bin/eulogia`. This setup needs neither Podman nor K3s.

Each HCL file defines one systemd service. Eulogia uses `hcl-rs` to read
the file, then replaces itself with `rungvx run`. systemd tracks the foreground
process, collects logs, and restarts the service on failure.

## Start a web server on one node

Save this [example](https://github.com/Xe/hydaelyn/blob/main/crates/eulogia/examples/web.hcl) as `web.hcl`.
The guest writes a greeting to its volume each time it starts.

```hcl
image = "docker.io/library/busybox:1.37"
command = ["sh", "-c", "cd /www && echo hello > index.html && exec httpd -f -p 8080"]
ports = [{ host = 8080, guest = 8080 }]
volumes = { site = "/www" }
```

Install and check the file on the node.

```sh
rungvx version
run0 install -D -m 0644 web.hcl /var/lib/eulogia/conf/web.hcl
eulogia web --check
run0 systemctl start eulogia@web.service
```

The check validates the configuration without downloading the image.
The first start can take time while gvx downloads the image.
Check for `hello` from the host.

```sh
curl --retry 10 --retry-connrefused --retry-delay 2 http://127.0.0.1:8080/
systemctl status eulogia@web.service
run0 journalctl -u eulogia@web.service -b
```

## Copy files into and out of a volume

Start the service first. Use `rungvx cp` with its private control socket.
The colon marks a path inside the guest. Use the guest mount path, not the host image filename.

For example, copy a file into the `site` volume and check it through HTTP.
Use `about.txt` because the example rewrites `index.html` at each start.

```sh
socket=/run/eulogia/web/control.sock
work=$(mktemp -d)
printf 'Hello from Eulogia\n' > "$work/about.txt"
run0 rungvx cp -S "$socket" "$work/about.txt" :/www/about.txt
curl -fsS http://127.0.0.1:8080/about.txt
```

Reverse the paths to copy the file back. Check that the two SHA-256 hashes match.

```sh
run0 rungvx cp -S "$socket" :/www/about.txt "$work/copy.txt"
run0 sha256sum "$work/about.txt" "$work/copy.txt"
```

Files under `/www` survive service restarts. For another service, change the socket
name and use a guest path from its `volumes` map. The socket exists only while
gvx runs. Never mount the same `.ext4` image on the host while gvx uses it.

## Distribute a service with a confext

Put `etc/eulogia/web.hcl` in the [confext tree](authoring.md).
Use root-owned files with mode `0644` and directories with mode `0755`.
The service runs under a dynamic user. Keep credentials out of these files.

At boot, `eulogia-start.service` queues one instance per name after provisioning
and fleet runtime installation. No per-instance enable step is necessary.
An instance reads the first available file in this order.

1. `/var/lib/eulogia/conf/web.hcl` supplies a node override.
2. `/etc/eulogia/web.hcl` supplies the confext default.

The override replaces the entire file. An invalid override fails the check.
Move the override out of the directory to restore the default.

After you install or update the confext, apply the change on the node.

```sh
run0 systemd-confext refresh
eulogia web --check &&
    run0 systemctl restart eulogia@web.service
```

To start all newly added services, run `run0 systemctl start eulogia-start.service`.
This scan leaves running instances unchanged. To retire a service, remove both
configuration sources and run `run0 systemctl stop eulogia@web.service`.
Stopping a service preserves its volumes.

## Configuration reference

Use 1 to 48 ASCII letters, digits, underscores, or hyphens for service and volume names.
Start each name with a letter or digit. Eulogia reserves the service name `conf` for node configuration.

| Field | Meaning |
| --- | --- |
| `image` | Required OCI image reference. Pin a digest for repeatable deployments. gvx uses its local cache first. |
| `command` | Optional argument list after the image. Omit it to use the image defaults. Only an explicit guest shell interprets shell commands. |
| `environment` | Optional string map, for example `environment = { LOG_LEVEL = "info" }`. |
| `ports` | Optional list of host and guest TCP ports from 1 to 65535. Each host port binds to IPv4 loopback. |
| `volumes` | Optional map from a named gvx volume to an absolute guest path. Each service has its own volumes. |

gvx stores each named volume in `/var/lib/eulogia/<name>/<volume>.ext4`.
In this example, gvx mounts `/var/lib/eulogia/web/site.ext4` at `/www` inside the guest.
Use `site` in HCL. gvx adds the file extension.
Stop the service before you copy the volume for a backup.

For `web`, systemd keeps cached images under
`/var/cache/eulogia/web`. The stop command uses `/run/eulogia/web/control.sock`.
gvx allows the guest ten seconds to exit before it sends SIGKILL.

## Weekly cache cleanup

`eulogia-prune.timer` runs weekly with a random delay of up to 30 minutes.
If the node misses a run, systemd schedules it after the timer starts again.
The job runs `rungvx system prune -f` for each service cache under
`/var/cache/eulogia`, including caches from retired services.
It keeps tagged images and persistent volumes.

Check the next run, start a cleanup manually, or read the log.

```sh
systemctl list-timers eulogia-prune.timer
run0 systemctl start eulogia-prune.service
run0 journalctl -u eulogia-prune.service
```
