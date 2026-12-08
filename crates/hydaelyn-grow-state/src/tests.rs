use super::*;
use std::cell::Cell;

#[test]
fn grows_gpt_images_with_512_and_4096_byte_sectors() -> Result<()> {
    for sector_size in [512, 4096] {
        let work = tempfile::tempdir()?;
        let path = work.path().join("disk.img");
        let disk = File::create_new(&path)?;
        disk.set_len(64 * MIB)?;

        let mut command = Command::new("sfdisk")
            .args(["--sector-size", &sector_size.to_string()])
            .arg(&path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        write!(
            command.stdin.take().unwrap(),
            "label: gpt\nsize=8MiB, type=uefi, name=ESP\nsize=16MiB, type=linux, name={STATE_LABEL}, attrs=50\n"
        )?;
        let output = command.wait_with_output()?;
        assert!(output.status.success(), "{output:?}");

        let mut table = Table::read(&path, sector_size)?;
        let initial = table.clone();
        disk.set_len(96 * MIB)?;
        let disk = File::open(&path)?;
        let new_last = last_usable_sector(&disk, 96 * MIB, &table)?;
        assert_eq!(new_last - table.lastlba, 32 * MIB / sector_size);
        assert!(last_usable_sector(&disk, 32 * MIB, &table).is_err());
        relocate_backup_gpt(&path, &mut table, new_last)?;

        let index = table.state_index(&initial.partitions[1].node, &initial.partitions[1].uuid)?;
        let new_size = table.target_size(index)?;
        extend_partition(&path, &mut table, index, 2, new_size)?;
        assert_eq!(table.target_size(index)?, new_size);
        assert_eq!(last_usable_sector(&disk, 96 * MIB, &table)?, new_last);
        assert_eq!(table.id, initial.id);
        assert_eq!(table.partitions[0], initial.partitions[0]);
        assert_eq!(new_size, 86 * MIB / sector_size);
        let mut old_state = initial.partitions[1].clone();
        old_state.size = new_size;
        assert_eq!(table.partitions[1], old_state);
    }
    Ok(())
}

#[test]
fn caps_growth_at_next_partition_and_requires_one_mib() -> Result<()> {
    let state = Partition {
        node: "/dev/vda5".into(),
        start: 2048,
        size: 4096,
        kind: LINUX_FILESYSTEM.into(),
        uuid: "state".into(),
        name: Some(STATE_LABEL.into()),
        attrs: None,
    };
    let next = Partition {
        node: "/dev/vda6".into(),
        start: 8191,
        size: 2048,
        kind: LINUX_FILESYSTEM.into(),
        uuid: "next".into(),
        name: None,
        attrs: None,
    };
    let mut table = Table {
        label: "gpt".into(),
        id: "disk".into(),
        unit: "sectors".into(),
        firstlba: 2048,
        lastlba: 16383,
        sectorsize: 512,
        partitions: vec![state, next],
    };
    assert_eq!(table.target_size(0)?, 4096);
    table.partitions[1].start += 1;
    assert_eq!(table.target_size(0)?, 6144);
    table.partitions[1].start = 2049;
    assert!(table.check_extents().is_err());
    Ok(())
}

#[test]
fn retries_kernel_update_after_table_has_already_grown() -> Result<()> {
    let bytes = Cell::new(16 * MIB);
    let expected = 18 * MIB;
    let result = reconcile_kernel_size(
        expected,
        || Ok(bytes.get()),
        || Err("kernel update failed".into()),
    );
    assert!(result.is_err());
    let updated = reconcile_kernel_size(
        expected,
        || Ok(bytes.get()),
        || {
            bytes.set(expected);
            Ok(())
        },
    )?;
    assert!(updated);
    let updated = reconcile_kernel_size(
        expected,
        || Ok(bytes.get()),
        || panic!("The kernel already reports the correct size."),
    )?;
    assert!(!updated);
    Ok(())
}
