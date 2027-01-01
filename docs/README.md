---
title: Hydaelyn documentation
navbar: Home
description: Learn how to build a Hydaelyn image, deploy a VM, and manage a fleet.
---

# Hydaelyn documentation

[Build your own fleet confext](fleet/custom-fleet.md) covers the experimental Yeet workflow.

Hydaelyn is an immutable Arch Linux distribution for x86-64 UEFI VMs.
The root filesystem is read-only. A separate partition preserves `/var` across OS updates.

**Hydaelyn is a proof of concept. Do not use it for anything you depend on.**

## Run Hydaelyn

- [Deploy a VM on AWS, Proxmox, or Vultr](deploy/README.md)
- [Publish a fleet policy and enroll nodes](fleet/README.md)
- [Install system extensions](extensions/README.md)
- [Update or recover a VM](update-and-recover.md)

## Build Hydaelyn

- [Build and release an image](build-and-release.md)
- [Run local tests](local-tests.md)
