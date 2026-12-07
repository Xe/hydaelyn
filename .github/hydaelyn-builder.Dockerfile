FROM registry.fedoraproject.org/fedora:44
RUN dnf -y install mkosi-26 mkosi-system-deps archlinux-keyring pacman qemu-system-x86-core qemu-img edk2-ovmf dosfstools mtools genisoimage openssl veritysetup gnupg2 openssh-clients erofs-utils ripgrep && dnf clean all
