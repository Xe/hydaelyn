# Hydaelyn

**Hydaelyn is a hacky proof of concept. Do not use it for anything you depend on.**

Hydaelyn is an immutable Arch Linux distribution for x86-64 UEFI VMs.
It uses a read-only EROFS root with native Zstandard compression and dm-verity.
A separate ext4 partition stores `/var` across all OS updates.

## Documentation

- [Build and release Hydaelyn](docs/build-and-release.md)
- [Enroll a VM in a fleet](docs/fleet-enrollment.md)
- [Create a Proxmox VM for the Xe fleet](docs/proxmox.md)
- [Boot Hydaelyn on AWS](docs/aws.md)
- [Boot Hydaelyn on Vultr](docs/vultr.md)
- [Build a fleet image with Yeet](docs/fleet-image-with-yeet.md)
- [Update and recover a VM](docs/update-and-recover.md)
- [Install and update K3s](docs/k3s.md)
- [Install and update Tailscale](docs/tailscale.md)
- [Build and distribute custom system extensions and confexts](docs/custom-extensions.md)
- [Run local tests](docs/local-tests.md)
