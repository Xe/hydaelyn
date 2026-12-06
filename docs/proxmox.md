# Create a Proxmox VM for the Xe fleet

Import a Hydaelyn QCOW2 as the boot disk. Add a NoCloud drive with the Xe fleet
feed URL. The VM fetches the signed fleet configuration on first boot.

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
version=v2026.12.06.1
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

Save the fleet URL in a custom user-data snippet. Keep the `instance-id`
unique and stable for this VM. Leave the cloud-init disk attached across boots.

```bash
mkdir -p /var/lib/vz/snippets

cat > "/var/lib/vz/snippets/hydaelyn-xe-$vmid-user.yaml" <<'EOF'
#cloud-config
hostname: xe-lab-01
write_files:
  - path: /var/lib/hydaelyn/fleet-seed-url
    owner: root:root
    permissions: '0600'
    content: |
      https://hydaelyn.xeiaso.net/fleet/xe
EOF

printf 'instance-id: hydaelyn-%s\n' "$uuid" \
  > "/var/lib/vz/snippets/hydaelyn-xe-$vmid-meta.yaml"

qm set "$vmid" --ide2 "$storage:cloudinit" --citype nocloud \
  --cicustom "user=local:snippets/hydaelyn-xe-$vmid-user.yaml,meta=local:snippets/hydaelyn-xe-$vmid-meta.yaml"

qm start "$vmid"
```

The `hostname` field requires an image with cloud-init hostname support.
For the published `v2026.12.06` image, use this option before a full VM start.
If the VM already has QEMU arguments, append the option to its `args` value.

```sh
qm set "$vmid" --args '-smbios type=11,value=io.systemd.stub.kernel-cmdline-extra=systemd.hostname=xe-lab-01'
```

On an image with hostname support, you can also place the fleet snippet in
`cicustom vendor=...`. Remove its `hostname` line to use the VM name from
Proxmox's generated user-data. [Proxmox cloud-init implementation](https://github.com/proxmox/qemu-server/blob/master/src/PVE/QemuServer/Cloudinit.pm#L101)

## Connect over SSH

Find the VM's IP address in your DHCP lease table. Run `ssh xe@VM_IP` with
a private key that matches a public key in the Xe fleet. Run `uname -n`
to check the guest hostname.

If the VM does not accept SSH, open its serial console with
`qm terminal "$vmid"`. [Proxmox cloud-init documentation](https://github.com/proxmox/pve-docs/blob/master/qm-cloud-init.adoc)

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
has a usable route to the fleet feed. [Proxmox bridge and VLAN setup](https://github.com/proxmox/pve-docs/blob/master/pve-network.adoc)
