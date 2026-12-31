---
title: "Build and distribute custom extensions"
navbar: Custom extensions
description: Build, sign, and publish system and configuration extensions.
---

# Build and distribute custom extensions

A system extension (sysext) adds programs and libraries under `/usr`. A configuration extension (confext) adds configuration under `/etc`. Each example below has its own signed update channel. You can install either extension independently.

| Component | File on the node | What it does |
| --- | --- | --- |
| `site-tools` (sysext) | `/usr/bin/site-hello` | Prints a greeting |
| `site-config` (confext) | `/etc/site/site-name` | Supplies the name in the greeting |

## Build the images

Run the builder examples in one Bash shell from the Hydaelyn repository root. Install `mkfs.erofs` and `fsck.erofs` from `erofs-utils`.

```bash
work=$(mktemp -d)
version=$(scripts/version)
tools=$work/site-tools
config=$work/site-config

mkdir -p "$tools/usr/bin" "$tools/usr/lib/extension-release.d"
cat > "$tools/usr/bin/site-hello" <<'SCRIPT'
#!/bin/sh
name=Hydaelyn
if [ -r /etc/site/site-name ]; then
    read -r name < /etc/site/site-name
fi
printf 'Hello from %s\n' "$name"
SCRIPT
chmod 0755 "$tools/usr/bin/site-hello"
cat > "$tools/usr/lib/extension-release.d/extension-release.site-tools" <<'RELEASE'
ID=hydaelyn
SYSEXT_LEVEL=1
ARCHITECTURE=x86-64
SYSEXT_SCOPE=system
RELEASE

mkdir -p "$config/etc/site" "$config/etc/extension-release.d"
printf '%s\n' Toronto > "$config/etc/site/site-name"
cat > "$config/etc/extension-release.d/extension-release.site-config" <<'RELEASE'
ID=hydaelyn
CONFEXT_LEVEL=1
CONFEXT_SCOPE=system
RELEASE

for component in site-tools site-config; do
    channel=$work/channel/$component
    mkdir -p "$channel"
    image=$channel/${component}_$version.raw
    mkfs.erofs -d0 -zzstd --workers=2 --all-root "$image" "$work/$component"
    fsck.erofs "$image"
done
```

The release file declares compatibility with Hydaelyn extension level 1. Its suffix must match the name that the node uses during activation, such as `site-tools.raw`. The download name includes a version so sysupdate can retain multiple releases. Keep credentials out of images served from a public channel.

## Add the transfer definitions to your base image

Run this block in your Hydaelyn checkout. It creates a complete `.transfer` file for each component.

```bash
for component in site-tools site-config; do
    directory=mkosi.extra/usr/lib/sysupdate.$component.d
    staged=/var/lib/hydaelyn/$component-staged
    mkdir -p "$directory"
    cat > "$directory/10-image.transfer" <<TRANSFER
[Transfer]
Verify=yes

[Source]
Type=url-file
Path=@UPDATE_URL@/$component
MatchPattern=${component}_@v.raw

[Target]
Type=regular-file
Path=$staged
MatchPattern=${component}_@v.raw
CurrentSymlink=$staged/current
InstancesMax=2
Mode=0644
TRANSFER
done
```

The directory name supplies the value for `--component`. Hydaelyn's `scripts/build` replaces `@UPDATE_URL@` with the HTTPS channel root. Sysupdate uses `@v` to extract the release version from each filename. After a successful download, sysupdate sets `current` to the new image and retains up to two versions.

Build and deploy the base image with these definitions. Supply the public release keyring that trusts your extension signer. The base image installs this keyring at `/usr/lib/systemd/import-pubring.pgp`. See [Build and release Hydaelyn](../build-and-release.md).

### Add a public signing key

The release keyring grants trust across all sysupdate components that use it, including base OS updates.
For a signer trusted only for your extension, use the component-specific command below.

To grant release-wide trust, start with the binary `release.gpg` used for your current base image.
On the builder, set `fingerprint` to the new key's full primary fingerprint.
Check it with the key owner through a trusted channel.
From a GnuPG keyring containing that public key, run:

```sh
gpg --output extension-public.gpg --export "$fingerprint"
test -s extension-public.gpg &&
    cat release.gpg extension-public.gpg > release-with-extensions.gpg
gpg --show-keys --with-fingerprint --with-subkey-fingerprint release-with-extensions.gpg
```

Check that the output lists the existing release keys and the expected new key.
Pass the combined file to the base image build:

```sh
scripts/build "$UPDATE_URL" release-with-extensions.gpg fleet.gpg
```

For GitHub Actions, set the repository variable `HYDAELYN_RELEASE_PUBLIC_KEY` to the output of
`base64 -w0 release-with-extensions.gpg`. Deploy the rebuilt base image before you publish manifests signed by the new key.
Keep the private key on the signing machine. Hydaelyn's `scripts/sign` requires a P-384 signing key.

For component-specific trust, distribute `extension-public.gpg` to the node through an existing trusted channel.
Install it in a root-owned directory and select it for each sysupdate invocation:

```sh
run0 install -D -m 0644 extension-public.gpg /var/lib/hydaelyn/keyrings/site-tools.gpg
run0 env SYSTEMD_OPENPGP_KEYRING=/var/lib/hydaelyn/keyrings/site-tools.gpg \
    /usr/lib/systemd/systemd-sysupdate --component=site-tools update
```

Use the same environment variable for `list` and future updates of this component.

## Sign and publish the channels

Set `GNUPGHOME` to your release signing keyring. Set `signer` to the full fingerprint of its P-384 signing key. On the builder, create a manifest and detached signature for each component.

```bash
for component in site-tools site-config; do
    channel=$work/channel/$component
    (cd "$channel" && sha256sum --binary "${component}_$version.raw") > "$channel/SHA256SUMS"
    scripts/sign "$signer" "$channel/SHA256SUMS" "$channel/SHA256SUMS.gpg"
done
```

Upload each component directory under the HTTPS channel root. For example, a node with the channel root `https://updates.example.org/stable` fetches these files for `site-tools`.

```text
https://updates.example.org/stable/site-tools/site-tools_v2026.12.09.1200.raw
https://updates.example.org/stable/site-tools/SHA256SUMS.gpg
https://updates.example.org/stable/site-tools/SHA256SUMS
```

Use your generated version in the filename. Upload the image first, then the signature, then the manifest. Keep versioned images immutable. Configure the server to revalidate the manifest and signature on each request. For automated releases, add your component to the build workflow and the component list in [scripts/publish](https://github.com/Xe/hydaelyn/blob/main/scripts/publish).

## Install and check the extensions

On a node running the new base image, download each component. The `list` command shows the versions sysupdate found.

```sh
for component in site-tools site-config; do
    run0 mkdir -p "/var/lib/hydaelyn/$component-staged"
    run0 /usr/lib/systemd/systemd-sysupdate --component="$component" list
    run0 /usr/lib/systemd/systemd-sysupdate --component="$component" update
done
```

Link each staged image into its discovery directory. Refresh both extensions and run the command.

```sh
run0 mkdir -p /var/lib/extensions /var/lib/confexts
run0 ln -sfn /var/lib/hydaelyn/site-tools-staged/current /var/lib/extensions/site-tools.raw
run0 ln -sfn /var/lib/hydaelyn/site-config-staged/current /var/lib/confexts/site-config.raw
run0 systemd-confext refresh
run0 systemd-sysext refresh
systemd-confext status
systemd-sysext status
site-hello
```

With both extensions active, the command prints `Hello from Toronto`. The links persist under `/var`, so Hydaelyn discovers both extensions on the next boot.

## Release an update or remove an extension

For each update, build and sign a new version. Publish it to the same component directory. On the node, repeat the component's `update` command. Refresh the corresponding extension or reboot. Restart any service that uses the changed files.

To remove the example confext, remove its discovery link and refresh the configuration. The program then uses its default greeting.

```sh
run0 rm /var/lib/confexts/site-config.raw
run0 systemd-confext refresh
site-hello
```

To remove the sysext, remove `/var/lib/extensions/site-tools.raw` and run `run0 systemd-sysext refresh`.
