---
title: Hydaelyn documentation
navbar: Home
description: Learn how to build a Hydaelyn image, deploy a VM, and manage a fleet.
---

# Hydaelyn documentation

Hydaelyn is an immutable Arch Linux distribution for x86-64 UEFI VMs.
The root filesystem is read-only. A separate partition preserves `/var` across OS updates.

**Hydaelyn is a proof of concept. Do not use it for anything you depend on.**

## Run Hydaelyn

- [Deploy a VM on AWS, Proxmox, or Vultr](deploy/README.md)
- [Build a fleet repository](fleet/custom-fleet.md) and [publish with GitHub Actions](fleet/publishing.md#publish-with-github-actions)
- [Enroll nodes or migrate an existing fleet](fleet/README.md)
- [Install system extensions](extensions/README.md)
- [Update or recover a VM](update-and-recover.md)

## Build Hydaelyn

- [Build and release an image](build-and-release.md)
- [Run local tests](local-tests.md)
