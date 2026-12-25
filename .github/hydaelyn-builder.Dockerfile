FROM debian:bookworm-slim AS debug-tools
RUN apt-get update && apt-get install -y --no-install-recommends busybox-static

FROM registry.fedoraproject.org/fedora:44
RUN dnf -y install gcc golang patch zstd file mtr mkosi-26 mkosi-system-deps archlinux-keyring pacman qemu-system-x86-core qemu-img edk2-ovmf dosfstools mtools genisoimage openssl veritysetup gnupg2 openssh-clients erofs-utils ripgrep && dnf clean all
COPY --from=debug-tools /bin/busybox /usr/local/libexec/hydaelyn-debug/busybox
