# K3s

Use one role configuration extension per node. Run
`scripts/build-k3s-role server server.yaml k3s-role.raw` for a server.
Use `agent` and an agent configuration with `server: https://SERVER:6443`
for a worker. The files use the native K3s YAML format.
Set a unique `node-name` in each node configuration.

Copy the role extension to `/var/lib/confexts/k3s-role.raw` as root.
Run `sudo systemctl reload-or-restart systemd-confext.service`.
On an agent, install the join token at
`/var/lib/hydaelyn/k3s/agent-token` with mode `0600`.
Then stage and activate K3s as root.

```sh
sudo hydaelyn-k3s stage
sudo hydaelyn-k3s activate
```

The server stores its generated token in `/var/lib/rancher/k3s/server`.
The server writes its admin kubeconfig to `/var/lib/rancher/k3s/k3s.yaml`.
Update servers before agents. Back up cluster state before a Kubernetes
minor-version update.

The base kernel has NFSv3 and NFSv4 modules. Host mounts and built-in Kubernetes
NFS volumes need `mount.nfs` from `nfs-utils`. Supply it through a separate
system extension on nodes that mount NFS.
