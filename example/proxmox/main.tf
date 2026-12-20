terraform {
  required_providers {
    proxmox = {
      source  = "bpg/proxmox"
      version = "~> 0.127.0" # x-release-please-version
    }
  }
}

provider "proxmox" {
  endpoint = "https://192.168.2.185:8006/"
  # because self-signed TLS certificate is in use
  insecure = true
}

locals {
  hydaelyn_version   = "v2026.12.20.0438"
  hydaelyn_qcow2_url = "https://hydaelyn.xeiaso.net/img/devel/install/hydaelyn_v2026.12.20.0438.qcow2"
}

resource "proxmox_download_file" "hydaelyn" {
  content_type       = "import"
  datastore_id       = "local"
  file_name          = "hydaelyn_${local.hydaelyn_version}.qcow2"
  node_name          = "shachi"
  url                = local.hydaelyn_qcow2_url
  checksum           = "84d66f7316d8a22a31768f175d481f48450dce5677303ff30cde4af0233c7a45"
  checksum_algorithm = "sha256"
}

resource "proxmox_virtual_environment_file" "cloud_config" {
  content_type = "snippets"
  datastore_id = "local"
  node_name    = "shachi"

  source_raw {
    data      = file("./scaeva.yaml")
    file_name = "hydaelyn-scaeva.cloud-config.yaml"
  }
}

resource "proxmox_virtual_environment_file" "meta" {
  content_type = "snippets"
  datastore_id = "local"
  node_name    = "shachi"

  source_raw {
    data = <<-EOF
    instance-id: hydaelyn-scaeva
    EOF

    file_name = "hydaelyn-scaeva.meta.yaml"
  }
}

resource "proxmox_virtual_environment_vm" "scaeva" {
  name      = "scaeva"
  node_name = "shachi"

  # should be true if qemu agent is not installed / enabled on the VM
  stop_on_destroy = true

  disk {
    datastore_id = "local-lvm"
    import_from  = proxmox_download_file.hydaelyn.id
    interface    = "virtio0"
    iothread     = true
    discard      = "on"
    size         = 32
  }

  agent {
    # read 'Qemu guest agent' section, change to true only when ready
    enabled = true

    wait_for_ip {
      ipv4 = true
    }
  }

  startup {
    order      = "3"
    up_delay   = "60"
    down_delay = "60"
  }

  cpu {
    cores = 2
    type  = "x86-64-v2-AES" # recommended for modern CPUs
  }

  memory {
    dedicated = 2048
    floating  = 2048 # set equal to dedicated to enable ballooning
  }

  initialization {
    ip_config {
      ipv4 {
        address = "dhcp"
      }
    }

    user_data_file_id = proxmox_virtual_environment_file.cloud_config.id
    meta_data_file_id = proxmox_virtual_environment_file.meta.id
  }

  network_device {
    bridge = "vmbr0"
  }

  operating_system {
    type = "l26"
  }

  machine = "q35"

  tpm_state {
    version = "v2.0"
  }

  bios = "ovmf"

  efi_disk {
    datastore_id      = "local-lvm"
    type              = "4m"
    pre_enrolled_keys = false # Secure Boot keys; set to false for unsigned kernels
  }

  serial_device {}

  tags = ["hydaelyn"]
}

resource "terraform_data" "ingressd" {
  for_each = {
    "scaeva" = proxmox_virtual_environment_vm.scaeva
  }

  triggers_replace = [
    each.value.mac_addresses,
    filesha256("./confexts/yeetfile.js"),
  ]

  connection {
    type    = "ssh"
    host    = each.value.ipv4_addresses[index(each.value.network_interface_names, "ens18")][0]
    user    = "xe"
    agent   = true
    timeout = "10m"
  }

  provisioner "local-exec" {
    command = <<-SH
      (cd confexts && go run github.com/TecharoHQ/yeet/cmd/yeet@v0.14.0)
      fsck.erofs ./confexts/var/ingressd-config_1.0.0_all_confext.raw
    SH
  }

  provisioner "file" {
    source      = "./confexts/var/ingressd-config_1.0.0_all_confext.raw"
    destination = "ingressd-config.raw"
  }

  provisioner "remote-exec" {
    inline = [<<-SH
      sudo -n install -D -m 0600 "$HOME/ingressd-config.raw" /var/lib/confexts/ingressd-config.raw
      sudo -n systemd-confext refresh --always-refresh=yes
      sudo -n systemctl daemon-reload
      sudo -n systemctl start yeet-sysupdate@ingressd.service
      sudo -n systemd-sysext refresh --always-refresh=yes
      sudo -n systemctl daemon-reload
      sudo -n systemctl restart ingressd.service
      sudo -n systemctl is-active ingressd.service
    SH
    ]
  }
}
