---
title: "gvx and gVisor"
navbar: gvx and gVisor
description: Install container runtimes and add a gVisor RuntimeClass to K3s.
---

# gvx and gVisor

The [gvx](https://gvx.gfire.dev/getting-started) extension installs `/usr/bin/rungvx`.
Use it to run containers without a daemon.
See [Eulogia](eulogia.md) for HCL configuration and systemd commands.
The `gvisor` extension installs `runsc`, its containerd shim, and the gVisor helper programs.
You can install each extension separately.

## Install the extensions

Build both images with `scripts/build-gvx VERSION` and `scripts/build-gvisor VERSION`.
Use the same Hydaelyn version for both commands. The gVisor build needs `zstd`.

The gvx build uses Go 1.27.5 to compile `rungvx` with `GOAMD64=v1` for older VMs.
Go needs network access to fetch any missing tools and modules.
When you update `extensions/gvx/version`, put the new module checksum in `extensions/gvx/module.sum`.
Use the `Sum` field from `go mod download -json z.gfire.dev/gvx@VERSION`.
The build checks the module checksum and CPU target before it creates the image.

A full [release](../build-and-release.md) includes both signed channels and the base image with the runtime installer.

Deploy the new base image. Add `gvx` and `gvisor` to the existing
[fleet extension list](../fleet/enrollment.md#set-reboot-and-extension-policy) and publish the fleet.
After the fleet update, check each target node.

```sh
systemd-sysext status
rungvx version
runsc --version
test -x /usr/bin/containerd-shim-runsc-v1
```

To try gvx as a regular user, run `rungvx run alpine:3.20 uname -a`.
This command downloads an image. K3s uses the separate gVisor extension for the RuntimeClass below.

The fleet installer skips installed images. To update a runtime, drain the node first.
Replace `gvisor` with `gvx` to update gvx.

```sh
run0 /usr/lib/systemd/systemd-sysupdate --component=gvisor update
run0 systemd-sysext refresh
```

## Configure K3s

On each [K3s node](k3s.md) that will run sandboxed pods, check that gVisor is installed.
Drain one node at a time. A restart interrupts the API on a single-server cluster.

K3s generates containerd's `config.toml` at startup. Edit the template instead.
For containerd 2.x, create
`/var/lib/rancher/k3s/agent/etc/containerd/config-v3.toml.tmpl` with this content.
If the template exists, keep its contents and add only the new table.
If you use a legacy `config.toml.tmpl`, migrate its settings before adding a v3 template.

```toml
{{ template "base" . }}

[plugins."io.containerd.cri.v1.runtime".containerd.runtimes.gvisor]
  runtime_type = "io.containerd.runsc.v1"
```

Restart K3s and check the generated configuration.

```sh
run0 systemctl restart hydaelyn-k3s.service
run0 grep -A3 gvisor /var/lib/rancher/k3s/agent/etc/containerd/config.toml
```

From a machine with cluster admin access, replace `NODE` with the node name.
Label only nodes with the handler. Return each drained node to service.

```sh
kubectl label node NODE hydaelyn.xeiaso.net/gvisor=true --overwrite
kubectl uncordon NODE
```

## Add the RuntimeClass

Apply this cluster-wide object once. The handler must match the table name in the template.
The label keeps pods off nodes that lack the handler.

```sh
kubectl apply -f - <<'YAML'
apiVersion: node.k8s.io/v1
kind: RuntimeClass
metadata:
  name: gvisor
handler: gvisor
scheduling:
  nodeSelector:
    hydaelyn.xeiaso.net/gvisor: "true"
YAML
```

Set `spec.template.spec.runtimeClassName: gvisor` in a Deployment.
For a Pod, set `spec.runtimeClassName`. Pods without this field keep the default runtime.

```sh
kubectl run gvisor-check --image=busybox:1.37 --restart=Never \
  --overrides='{"spec":{"runtimeClassName":"gvisor"}}' --command -- dmesg
kubectl wait --for=jsonpath='{.status.phase}'=Succeeded pod/gvisor-check --timeout=120s
kubectl logs gvisor-check | grep 'Starting gVisor' && \
kubectl delete pod gvisor-check
```

If the check fails, inspect `kubectl describe pod gvisor-check` before deletion.
Check the node label, handler name, and `journalctl -u hydaelyn-k3s.service`.

To roll back, remove `runtimeClassName` from workloads and replace their pods.
Delete the RuntimeClass with `kubectl delete runtimeclass gvisor`.
Remove the node labels and the gVisor table. Restart K3s on each affected node.

See the [K3s template guide](https://docs.k3s.io/advanced#configuring-containerd)
and [gVisor containerd guide](https://gvisor.dev/docs/user_guide/containerd/quick_start/).
