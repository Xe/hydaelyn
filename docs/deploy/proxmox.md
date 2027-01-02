---
title: "Create a Proxmox VM for the Xe fleet"
navbar: Proxmox
description: Import a QCOW2 disk and configure a NoCloud drive for the Xe fleet.
---

# Create a Proxmox VM for the Xe fleet

Use an x86-64 Hydaelyn QCOW2 with Yeet confext activation support.
On first boot, Hydaelyn reads the bootstrap URL and SHA256 from a NoCloud drive.
The bootstrap supplies the public key for signed fleet updates.

**The Xe fleet grants Xe passwordless root access and enables automatic reboots.**
For an independent fleet, [publish your own bootstrap](../fleet/custom-fleet.md) with `FLEET_ACTIVATE=yes`.
Use your own administrator account and SSH public key.

## Create the VM

Run these commands as root on the Proxmox node. Choose an unused VM ID.
This example uses `local-lvm` for disks and `vmbr0` for networking.
Connect the VM to a bridge and VLAN with an IPv4 DHCP server.
Enable **Snippets** on the `local` storage.

```bash
vmid=120
storage=local-lvm
bridge=vmbr0
uuid=$(cat /proc/sys/kernel/random/uuid)
version=REPLACE_WITH_IMAGE_VERSION
image=/var/tmp/hydaelyn_$version.qcow2

curl -fL "https://hydaelyn.xeiaso.net/img/devel/install/hydaelyn_$version.qcow2" -o "$image"

qm create "$vmid" --name hydaelyn-xe --ostype l26 \
  --machine q35 --bios ovmf --cores 2 --memory 1024 \
  --smbios1 "uuid=$uuid" --net0 "virtio,bridge=$bridge" \
  --serial0 socket --vga serial0

qm set "$vmid" --efidisk0 "$storage:1,efitype=4m,pre-enrolled-keys=0"
qm set "$vmid" --virtio0 "$storage:0,import-from=$image"
qm set "$vmid" --boot 'order=virtio0'
```

Hydaelyn uses an unsigned unified kernel image. Leave Secure Boot disabled.
The EFI disk stores the VM's firmware settings. [Proxmox `qm` reference](https://github.com/proxmox/pve-docs/blob/master/generated/qm.1-synopsis.adoc)

To give `/var` more space, shut down the VM and enlarge its boot disk.
Images with boot-time state growth extend the state partition and its ext4
filesystem on the next boot.

```sh
qm resize "$vmid" virtio0 +20G
```

## Attach the NoCloud seed

Check the AMD64 URL and SHA256 against the [Xe/fleet README](https://github.com/Xe/fleet#amd64).
For your own fleet, replace both values with the URL and SHA256 from your trusted build.
Omit `fleet_url`. Keep a unique and stable `instance-id` for this VM.
Leave the NoCloud drive attached across boots.
Allow outbound HTTPS to the bootstrap and the signed update channel.

```bash
mkdir -p /var/lib/vz/snippets

cat > "/var/lib/vz/snippets/hydaelyn-xe-$vmid-user.yaml" <<'EOF'
version: 1
hostname: xe-lab-01
confexts:
  - url: https://files.xeiaso.net/hydaelyn/fleet/homelab/bootstrap/fleet-xe/amd64/fleet-xe-updates.raw
    sha256: "4e3ec0c8bf9b66b3fb78533613c8fa5fe3e4ac4e91a6765ae1b8355c6fb4c794"
EOF

printf 'instance-id: hydaelyn-%s\n' "$uuid" \
  > "/var/lib/vz/snippets/hydaelyn-xe-$vmid-meta.yaml"

qm set "$vmid" --ide2 "$storage:cloudinit" --citype nocloud \
  --cicustom "user=local:snippets/hydaelyn-xe-$vmid-user.yaml,meta=local:snippets/hydaelyn-xe-$vmid-meta.yaml"

qm start "$vmid"
```

To use the Proxmox VM name, remove `hostname` from the native snippet.
Pass the snippet as `cicustom vendor=...` and let Proxmox generate `user-data`.
Existing snippets with `#cloud-config` on the first line also work.
[NoCloud input formats and legacy enrollment](../fleet/enrollment.md#enroll-with-a-nocloud-drive)

## Connect over SSH

Find the IP address of the VM in your DHCP lease table.
Use a private key that matches a public key in the fleet.
For your own fleet, replace `xe` and `fleet-xe` with your administrator and component names.

```sh
ssh xe@VM_IP
uname -n
run0 systemd-confext status
systemctl list-timers yeet-sysupdate@fleet-xe.timer
```

Check that `systemd-confext status` lists `fleet-xe` and `fleet-xe-updates`.

If the VM does not accept SSH, open its serial console with
`qm terminal "$vmid"`. Look for `Hydaelyn required configuration is ready.`
From a guest shell, inspect the journal with
`run0 journalctl -b -u hydaelyn-provision.service -u hydaelyn-required.service -u yeet-sysupdate@fleet-xe.service`.
[Proxmox NoCloud drive documentation](https://github.com/proxmox/pve-docs/blob/master/qm-cloud-init.adoc)

## Diagnose a missing IPv4 lease

Hydaelyn uses systemd-networkd for DHCP. The Proxmox cloud-init
`ipconfig0` setting does not configure guest networking on this image.

On the Proxmox node, capture DHCP traffic on the VM's first NIC during boot.
Replace `120` with your VM ID.

```sh
timeout 45 tcpdump -eni tap120i0 -vv 'udp port 67 or udp port 68'
```

- If you see Discover without Offer, check the bridge, VLAN, firewall, and DHCP server.
- If you see an Offer or NAK, compare the server log for the VM's MAC address.
- If you see no Discover, look for the NIC and networkd messages on the VM console.

An IPv6 address in the cloud-init network table can appear before the guest
has a usable route to the update channel. [Proxmox bridge and VLAN setup](https://github.com/proxmox/pve-docs/blob/master/pve-network.adoc)
