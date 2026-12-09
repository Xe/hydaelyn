# Hydaelyn

**Hydaelyn is a hacky proof of concept. Do not use it for anything you depend on.**

Hydaelyn is an immutable Arch Linux distribution for x86-64 UEFI VMs.
It uses a read-only EROFS root with native Zstandard compression and dm-verity.
A separate ext4 partition stores `/var` across all OS updates.

## Documentation

- [Build and release Hydaelyn](docs/build-and-release.md)
- [Publish fleet policy and enroll nodes](docs/fleet/README.md)
- [Deploy Hydaelyn on AWS, Proxmox, or Vultr](docs/deploy/README.md)
- [Update and recover a VM](docs/update-and-recover.md)
- [System extensions](docs/extensions/README.md)
- [Run local tests](docs/local-tests.md)
