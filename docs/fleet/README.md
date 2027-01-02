---
title: "Fleet management"
navbar: Fleet management
description: Publish fleet policy, enroll nodes, and stage updates.
---

# Fleet management

For a new fleet, use Yeet to build a configuration extension (confext).
Each node uses a pinned bootstrap image to get the channel URL and signing key.
The fleet administrator can change accounts, SSH access and system services on all enrolled nodes.

1. [Create a fleet repository](custom-fleet.md) with your own signing key.
2. [Define accounts and policy](configuration.md) in `fleet.json`.
3. [Publish with GitHub Actions](publishing.md#publish-with-github-actions).
4. Enroll a new node with a [pinned bootstrap](enrollment.md#enroll-with-a-pinned-bootstrap)
   or a [signed offline bundle](enrollment.md#offline-channel-enrollment).
5. [Check updates](yeet.md#check-a-fleet-confext) and [recover access](../update-and-recover.md).

[Xe/fleet](https://github.com/Xe/fleet) shows a complete GitHub Actions workflow.
Use your own keys and storage prefix. The Xe bootstrap grants Xe administrator access.

For an agent-assisted setup, use the [fleet repository skill](../skills/hydaelyn-fleet-repo/SKILL.md).
Use the [fleet configuration skill](../skills/hydaelyn-fleet/SKILL.md) for account and policy changes.

## Existing nodes

If a node uses `fleet.raw`, [migrate the legacy fleet](enrollment.md#migrate-a-legacy-fleet)
or continue to use [legacy fleet publishing](publishing.md#legacy-fleet-publishing).
An OS update alone leaves the legacy fleet in place.
