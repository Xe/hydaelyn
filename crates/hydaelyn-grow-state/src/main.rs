use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::error::Error;
use std::fs::{File, canonicalize};
use std::io::Write;
use std::os::unix::fs::{FileExt, FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const STATE_LABEL: &str = "hydaelyn-state";
const LINUX_FILESYSTEM: &str = "0fc63daf-8483-4772-8e79-3d69d8477de4";
const MIB: u64 = 1024 * 1024;
const GPT_WRITE_OPTIONS: &[&str] = &[
    "--lock=no",
    "--no-reread",
    "--no-tell-kernel",
    "--wipe",
    "never",
    "--wipe-partitions",
    "never",
];

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct BlockDevice {
    pkname: String,
    partn: serde_json::Value,
    partlabel: String,
    parttype: String,
    partuuid: String,
}

#[derive(Deserialize)]
struct BlockDevices {
    blockdevices: Vec<BlockDevice>,
}

impl BlockDevice {
    fn identify(partition: &Path) -> Result<Self> {
        let info: BlockDevices = read_json(
            Command::new("lsblk")
                .args([
                    "--nodeps",
                    "--json",
                    "--output",
                    "PKNAME,PARTN,PARTLABEL,PARTTYPE,PARTUUID",
                ])
                .arg(partition),
        )?;
        let [device]: [Self; 1] = info
            .blockdevices
            .try_into()
            .map_err(|_| format!("Expected one block device at {}.", partition.display()))?;
        if device.partlabel != STATE_LABEL
            || !device.parttype.eq_ignore_ascii_case(LINUX_FILESYSTEM)
        {
            return Err("The state device has the wrong GPT label or type.".into());
        }
        Ok(device)
    }

    fn number(&self) -> Result<u32> {
        let number = match &self.partn {
            serde_json::Value::Number(number) => u32::try_from(number.as_u64().unwrap_or(0))?,
            serde_json::Value::String(number) => number.parse::<u32>()?,
            _ => 0,
        };
        if number == 0 {
            return Err("The state device has no valid partition number.".into());
        }
        Ok(number)
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct Partition {
    node: PathBuf,
    start: u64,
    size: u64,
    #[serde(rename = "type")]
    kind: String,
    uuid: String,
    name: Option<String>,
    attrs: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct Table {
    label: String,
    id: String,
    unit: String,
    firstlba: u64,
    lastlba: u64,
    sectorsize: u64,
    partitions: Vec<Partition>,
}

#[derive(Deserialize)]
struct PartitionTable {
    partitiontable: Table,
}

impl Table {
    fn read(disk: &Path, sector_size: u64) -> Result<Self> {
        let table: PartitionTable = read_json(
            Command::new("sfdisk")
                .arg("--json")
                .args(["--sector-size", &sector_size.to_string()])
                .arg(disk),
        )?;
        let table = table.partitiontable;
        if table.label != "gpt" || table.unit != "sectors" || table.sectorsize != sector_size {
            return Err("Expected a GPT table with the disk's logical sector size.".into());
        }
        table.check_extents()?;
        Ok(table)
    }

    fn check_extents(&self) -> Result<()> {
        let mut entries: Vec<_> = self.partitions.iter().collect();
        entries.sort_unstable_by_key(|entry| entry.start);
        let mut next_start = self.firstlba;
        for entry in entries {
            let end = entry
                .start
                .checked_add(entry.size)
                .ok_or("GPT partition end overflowed.")?;
            if entry.start < next_start || entry.size == 0 || end - 1 > self.lastlba {
                return Err("The GPT contains an overlapping or out-of-bounds partition.".into());
            }
            next_start = end;
        }
        Ok(())
    }

    fn state_index(&self, partition: &Path, uuid: &str) -> Result<usize> {
        let matches: Vec<_> = self
            .partitions
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                entry.name.as_deref() == Some(STATE_LABEL) || entry.uuid.eq_ignore_ascii_case(uuid)
            })
            .collect();
        if let [(index, entry)] = matches.as_slice()
            && entry.name.as_deref() == Some(STATE_LABEL)
            && entry.uuid.eq_ignore_ascii_case(uuid)
            && entry.kind.eq_ignore_ascii_case(LINUX_FILESYSTEM)
            && entry.node == partition
        {
            return Ok(*index);
        }
        Err("Expected one GPT entry that matches the state device.".into())
    }

    fn target_size(&self, index: usize) -> Result<u64> {
        let state = &self.partitions[index];
        let table_end = self.lastlba.checked_add(1).ok_or("GPT end overflowed.")?;
        let end = self
            .partitions
            .iter()
            .filter(|entry| entry.start > state.start)
            .map(|entry| entry.start)
            .min()
            .unwrap_or(table_end);
        let alignment = MIB / self.sectorsize;
        let available = end - state.start;
        let aligned = available / alignment * alignment;
        if aligned.saturating_sub(state.size) < alignment {
            return Ok(state.size);
        }
        Ok(aligned)
    }
}

fn main() {
    if let Err(error) = grow_state() {
        eprintln!("Cannot grow the Hydaelyn state partition: {error}");
        std::process::exit(1);
    }
}

fn grow_state() -> Result<()> {
    let label = Path::new("/dev/disk/by-label").join(STATE_LABEL);
    let partition = canonicalize(&label)?;
    let device = BlockDevice::identify(&partition)?;
    let disk = canonicalize(Path::new("/dev").join(&device.pkname))?;
    let number = device.number()?;
    let disk_file = File::open(&disk)?;
    if !disk_file.metadata()?.file_type().is_block_device() {
        return Err("The parent disk is not a block device.".into());
    }
    disk_file.lock()?;
    if disk_file.metadata()?.rdev() != disk.metadata()?.rdev()
        || canonicalize(label)? != partition
        || BlockDevice::identify(&partition)? != device
    {
        return Err("The state device changed while acquiring the disk lock.".into());
    }

    let sector_size = blockdev("--getss", &disk)?;
    let disk_bytes = blockdev("--getsize64", &disk)?;
    let mut table = Table::read(&disk, sector_size)?;
    let index = table.state_index(&partition, &device.partuuid)?;
    let old_bytes = table.partitions[index]
        .size
        .checked_mul(sector_size)
        .ok_or("State partition size overflowed.")?;
    if blockdev("--getsize64", &partition)? > old_bytes {
        return Err("The kernel reports a larger state partition than the GPT.".into());
    }

    let new_last = last_usable_sector(&disk_file, disk_bytes, &table)?;
    let old_sectors = table.partitions[index].size;
    if new_last != table.lastlba {
        relocate_backup_gpt(&disk, &mut table, new_last)?;
    }
    let new_sectors = table.target_size(index)?;
    if new_sectors > old_sectors {
        extend_partition(&disk, &mut table, index, number, new_sectors)?;
    }

    let expected_bytes = new_sectors
        .checked_mul(sector_size)
        .ok_or("State partition size overflowed.")?;
    let updated = reconcile_kernel_size(
        expected_bytes,
        || blockdev("--getsize64", &partition),
        || {
            // Keep the device present so systemd retains the /var mount job.
            // resizepart takes the length in 512-byte sectors on every disk.
            run(Command::new("resizepart")
                .arg(&disk)
                .arg(number.to_string())
                .arg((expected_bytes / 512).to_string()))?;
            Ok(())
        },
    )?;
    if updated || new_sectors > old_sectors {
        println!("The state partition now has {expected_bytes} bytes.");
    } else {
        println!("The state partition is already at its target size.");
    }
    Ok(())
}

fn last_usable_sector(disk: &File, bytes: u64, table: &Table) -> Result<u64> {
    let sector_size = table.sectorsize;
    if !matches!(sector_size, 512 | 1024 | 2048 | 4096)
        || !bytes.is_multiple_of(sector_size)
        || bytes / sector_size < 3
    {
        return Err("The disk has invalid logical sector geometry.".into());
    }
    // sfdisk reports the old usable range until it moves the backup GPT.
    // The primary header records the old location of the backup header.
    let mut header = [0; 92];
    disk.read_exact_at(&mut header, sector_size)?;
    let header_lba = |offset| u64::from_le_bytes(header[offset..offset + 8].try_into().unwrap());
    let backup = header_lba(32);
    let disk_end = bytes / sector_size - 1;
    if &header[..8] != b"EFI PART"
        || header_lba(24) != 1
        || header_lba(40) != table.firstlba
        || header_lba(48) != table.lastlba
        || table.firstlba > table.lastlba
        || backup <= table.lastlba
        || backup > disk_end
    {
        return Err("The GPT bounds do not match the disk geometry.".into());
    }
    Ok(table.lastlba + (disk_end - backup))
}

fn relocate_backup_gpt(disk: &Path, table: &mut Table, last_lba: u64) -> Result<()> {
    run(Command::new("sfdisk")
        .args(GPT_WRITE_OPTIONS)
        .args(["--sector-size", &table.sectorsize.to_string()])
        .args(["--relocate", "gpt-bak-std"])
        .arg(disk))?;
    table.lastlba = last_lba;
    if Table::read(disk, table.sectorsize)? != *table {
        return Err("The GPT changed unexpectedly after relocation.".into());
    }
    Ok(())
}

fn extend_partition(
    disk: &Path,
    table: &mut Table,
    index: usize,
    number: u32,
    size: u64,
) -> Result<()> {
    let mut command = Command::new("sfdisk")
        .args(GPT_WRITE_OPTIONS)
        .args(["--sector-size", &table.sectorsize.to_string()])
        .args(["-N", &number.to_string()])
        .arg(disk)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("LC_ALL", "C")
        .spawn()?;
    let write = writeln!(command.stdin.take().unwrap(), "size={size}");
    let output = command.wait_with_output()?;
    if !output.status.success() {
        return Err(format!(
            "sfdisk could not extend partition {number}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    write?;
    table.partitions[index].size = size;
    if Table::read(disk, table.sectorsize)? != *table {
        return Err("The GPT changed unexpectedly after resizing.".into());
    }
    Ok(())
}

fn reconcile_kernel_size(
    expected: u64,
    read_size: impl Fn() -> Result<u64>,
    update: impl FnOnce() -> Result<()>,
) -> Result<bool> {
    let current = read_size()?;
    if current == expected {
        return Ok(false);
    }
    if current > expected {
        return Err("The kernel reports a larger state partition than expected.".into());
    }
    update()?;
    if read_size()? != expected {
        return Err("The kernel did not report the new state partition size.".into());
    }
    Ok(true)
}

fn blockdev(option: &str, device: &Path) -> Result<u64> {
    let output = run(Command::new("blockdev").arg(option).arg(device))?;
    Ok(String::from_utf8(output)?.trim().parse()?)
}

fn read_json<T: DeserializeOwned>(command: &mut Command) -> Result<T> {
    Ok(serde_json::from_slice(&run(command)?)?)
}

fn run(command: &mut Command) -> Result<Vec<u8>> {
    let output = command.env("LC_ALL", "C").output()?;
    if !output.status.success() {
        return Err(format!(
            "{command:?} failed with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    Ok(output.stdout)
}

#[cfg(test)]
mod tests;
