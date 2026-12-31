---
title: "K3s"
navbar: K3s
description: Configure and update a K3s server or agent.
---

# K3s

Use one role configuration extension per node. Run
`scripts/build-k3s-role server server.yaml k3s-role.raw` for a server.
Use `agent` and an agent configuration with `server: https://SERVER:6443`
for a worker. The files use the native K3s YAML format.
Set a unique `node-name` in each node configuration.

Copy the role extension to `/var/lib/confexts/k3s-role.raw` as root.
Run `systemctl reload-or-restart systemd-confext.service`.
On an agent, install the join token at
`/var/lib/hydaelyn/k3s/agent-token` with mode `0600`.
Then stage and activate K3s as root.

```sh
run0 hydaelyn-k3s stage
run0 hydaelyn-k3s activate
```

For automatic installation, add `"extensions": ["k3s"]` to the signed fleet
configuration. Install each node's role configuration first. On agents,
install the join token before you start the fleet extension service. If the
role configuration arrives after fleet enrollment, run
`systemctl start hydaelyn-fleet-extensions.service`.
[Fleet extension policy](../fleet/enrollment.md#set-reboot-and-extension-policy)

The server stores its generated token in `/var/lib/rancher/k3s/server`.
The server writes its admin kubeconfig to `/var/lib/rancher/k3s/k3s.yaml`.
Update servers before agents. Back up cluster state before a Kubernetes
minor-version update.

The base kernel has NFSv3 and NFSv4 modules. Host mounts and built-in Kubernetes
NFS volumes need `mount.nfs` from `nfs-utils`. Supply it through a separate
system extension on nodes that mount NFS.

To isolate selected pods, [add a gVisor RuntimeClass](runtimes.md#configure-k3s).

## Runtime bundle

The amd64 extension contains the launcher and its matching helpers under
`/usr/lib/k3s/<version>/bin`. The launcher uses that directory for CNI and
multicall commands. It ignores cached binaries and custom CNI plugins in
`/var/lib/rancher/k3s/data`. Package required plugins before migrating a node.
Keep the datastore, tokens, snapshots and workload state in place.

Run `/usr/libexec/hydaelyn-k3s --verify` to check the installed bundle.
The service checks file digests, modes and link targets before each start.
The bundled iptables detector selects the backend without changing links.

To update K3s, change the version, source commit and both SHA-256 pins in
the build inputs together. Review the launcher patch, the iptables dispatch
and the cache directory hash in `tests/k3s-bundle`. The builder needs Go,
patch and an executable workspace. Run the following checks from the repo.

```sh
scripts/build-k3s v2000.01.01
tests/k3s-bundle dist/v2000.01.01/k3s/k3s_v2000.01.01.raw
HYDAELYN_TEST_K3S=1 tests/build-smoke-fixtures mkosi.work/m2-smoke
tests/vm-smoke mkosi.work/m2-smoke k3s
```

Only the disposable smoke upgrade uses the staged M2 mount patch.
Before promotion, inspect both nodes in `mkosi.work/mounts-k3s/`.
Compare execution paths, nested mounts and container root filesystems.
Save the node and CRI versions with the mount evidence for M3.
Stop on missing audit evidence, unexpected writable executable mounts
or failed workloads.

For recovery, drain the canary. Restore the matching OS, extension and
mount profile together. Preserve the state directory. If the datastore
schema changed, follow the recovery procedure for that K3s version
before starting the previous release.
