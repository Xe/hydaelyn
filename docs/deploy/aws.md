---
title: "Boot Hydaelyn on AWS"
navbar: AWS
description: Import a disk image, register an AMI, and launch an EC2 instance.
---

# Boot Hydaelyn on AWS

Import the Hydaelyn disk into Amazon EBS. Register a UEFI AMI from the
snapshot. On first boot, the Hydaelyn provisioner reads EC2 user data through
IMDSv2 and enrolls the instance in your fleet.

## Prepare the disk and user data

Use an x86-64 Hydaelyn image with Yeet confext activation support.
[Publish your own fleet](../fleet/custom-fleet.md) with `FLEET_ACTIVATE=yes`.
Include your SSH public key in an administrator account.
Fleet administrators have passwordless root access.
Allow outbound HTTPS to the bootstrap and the signed update channel.

The [pinned bootstrap](../fleet/enrollment.md#enroll-with-a-pinned-bootstrap) supplies the public key for fleet updates.
For an older fleet that uses `fleet_url`, see [legacy enrollment](../fleet/enrollment.md#enroll-with-a-nocloud-drive).

Replace the version and path with the values for your image. The example
uses the path of a local build from the root of the checkout.

```sh
version=REPLACE_WITH_IMAGE_VERSION
qcow2="dist/$version/install/hydaelyn_$version.qcow2"
raw="hydaelyn_$version.raw"

qemu-img convert -f qcow2 -O raw "$qcow2" "$raw"
qemu-img info "$raw"
```

Save this file as `aws-user-data.yaml`. Replace the hostname and URL.
Use the SHA256 of your trusted local AMD64 bootstrap for `sha256`.
Omit `fleet_url`.
If you omit the hostname, Hydaelyn uses the EC2 private hostname.
Existing snippets with `#cloud-config` on the first line also work.

```yaml
version: 1
hostname: hydaelyn-ec2-01
confexts:
  - url: https://updates.example.org/stable/bootstrap/fleet-example/amd64/fleet-example-updates.raw
    sha256: "REPLACE_WITH_64_HEX_DIGITS"
```

## Import the disk into EBS

Configure AWS CLI credentials. Use a private Amazon S3 bucket in the same
Region as the AMI. Configure the VM Import/Export `vmimport` role with access
to that bucket. Make sure that your identity can pass the role.
[AWS import permissions](https://docs.aws.amazon.com/vm-import/latest/userguide/required-permissions.html)

Replace the Region and bucket with your values. Keep this shell open for
the remaining AWS commands.

```sh
export AWS_REGION=us-east-1 AWS_PAGER=""
bucket=REPLACE_WITH_IMPORT_BUCKET
key="hydaelyn/$raw"

aws s3 cp "$raw" "s3://$bucket/$key"

task_id=$(aws ec2 import-snapshot \
  --description "Hydaelyn $version" \
  --disk-container "Format=RAW,UserBucket={S3Bucket=$bucket,S3Key=$key}" \
  --query ImportTaskId --output text)
```

Run this command until the task reports `completed`. Record the `SnapshotId`.
If the task fails, read `StatusMessage`.
[AWS snapshot import](https://docs.aws.amazon.com/vm-import/latest/userguide/vmimport-import-snapshot.html)

```sh
aws ec2 describe-import-snapshot-tasks --import-task-ids "$task_id" \
  --query 'ImportSnapshotTasks[0].SnapshotTaskDetail'
```

## Register the AMI

Replace the snapshot ID. Hydaelyn uses an unsigned unified kernel image.
Register the AMI in UEFI mode with an empty default UEFI variable store.
[AWS AMI boot mode](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/set-ami-boot-mode.html)
[AWS Secure Boot defaults](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/how-uefi-secure-boot-works.html)

```sh
snapshot_id=snap-REPLACE_ME
ami_id=$(aws ec2 register-image \
  --name "hydaelyn-$version" \
  --architecture x86_64 --virtualization-type hvm \
  --boot-mode uefi --ena-support --root-device-name /dev/sda1 \
  --block-device-mappings "DeviceName=/dev/sda1,Ebs={SnapshotId=$snapshot_id,VolumeType=gp3,DeleteOnTermination=true}" \
  --query ImageId --output text)

aws ec2 wait image-available --image-ids "$ami_id"
```

## Start the instance

Choose an x86-64 instance type with UEFI support. This example uses
`t3.small` in a public subnet with an internet gateway. Use a security group
that permits inbound TCP 22 from your SSH client. Allow outbound HTTPS to
the fleet and OS update servers.
[AWS instance boot modes](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/instance-type-boot-mode.html)

```sh
subnet_id=subnet-REPLACE_ME
security_group_id=sg-REPLACE_ME

instance_id=$(aws ec2 run-instances \
  --image-id "$ami_id" --instance-type t3.small \
  --subnet-id "$subnet_id" --security-group-ids "$security_group_id" \
  --associate-public-ip-address \
  --metadata-options HttpEndpoint=enabled,HttpTokens=required \
  --user-data file://aws-user-data.yaml \
  --query 'Instances[0].InstanceId' --output text)

aws ec2 wait instance-running --instance-ids "$instance_id"

aws ec2 describe-instances --instance-ids "$instance_id" \
  --query 'Reservations[0].Instances[0].[CurrentInstanceBootMode,PublicIpAddress]' \
  --output text
```

## Connect over SSH

Replace `operator` with your fleet administrator name.
Replace `fleet-example` with your component name. Replace `INSTANCE_IP`
with the public IP from the command output. Use the private key for that
fleet account.

```sh
ssh operator@INSTANCE_IP
run0 journalctl -b -u hydaelyn-provision.service
run0 journalctl -b -u hydaelyn-required.service -u yeet-sysupdate@fleet-example.service
run0 systemd-confext status
systemctl list-timers yeet-sysupdate@fleet-example.timer
findmnt /var
```

Check the provisioning log for `Reading provisioning data from EC2.`
and `Provisioning complete.`
Check that `systemd-confext status` lists `fleet-example` and `fleet-example-updates`.

If SSH fails, read the instance system log in EC2.
If the kernel cannot find the boot disk, check that the unified kernel image includes the NVMe driver.
If the provisioner cannot read user data, check that the instance enables the IPv4 metadata endpoint.
[AWS instance console output](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/instance-console.html)
