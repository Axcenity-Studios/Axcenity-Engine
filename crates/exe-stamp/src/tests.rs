use super::*;

fn details() -> Details {
    Details {
        product: "Axcenity Engine".to_owned(),
        version: "0.4.0-alpha.1".to_owned(),
        description: "Axcenity Editor".to_owned(),
        original_name: "axcenity-editor.exe".to_owned(),
        company: "Axcenity Engine".to_owned(),
        copyright: "Copyright 2026 Paul Janota and contributors".to_owned(),
    }
}

/// The smallest 64-bit Windows program editpe reads: headers and one
/// `.text` section holding `ret`, no resources.
fn tiny_program() -> Vec<u8> {
    fn put(out: &mut [u8], at: usize, bytes: &[u8]) {
        out[at..at + bytes.len()].copy_from_slice(bytes);
    }
    let mut out = vec![0u8; 0x400];
    put(&mut out, 0, b"MZ");
    put(&mut out, 0x3c, &0x40u32.to_le_bytes());
    put(&mut out, 0x40, b"PE\0\0");
    // COFF header: x86-64, one section, a PE32+ optional header, executable.
    let coff = 0x44;
    put(&mut out, coff, &0x8664u16.to_le_bytes());
    put(&mut out, coff + 2, &1u16.to_le_bytes());
    put(&mut out, coff + 16, &240u16.to_le_bytes());
    put(&mut out, coff + 18, &0x0022u16.to_le_bytes());
    let opt = coff + 20;
    put(&mut out, opt, &0x20bu16.to_le_bytes());
    put(&mut out, opt + 4, &0x200u32.to_le_bytes()); // size of code
    put(&mut out, opt + 16, &0x1000u32.to_le_bytes()); // entry point
    put(&mut out, opt + 20, &0x1000u32.to_le_bytes()); // base of code
    put(&mut out, opt + 24, &0x1_4000_0000u64.to_le_bytes()); // image base
    put(&mut out, opt + 32, &0x1000u32.to_le_bytes()); // section alignment
    put(&mut out, opt + 36, &0x200u32.to_le_bytes()); // file alignment
    put(&mut out, opt + 40, &6u16.to_le_bytes()); // OS version 6.0
    put(&mut out, opt + 48, &6u16.to_le_bytes()); // subsystem version 6.0
    put(&mut out, opt + 56, &0x2000u32.to_le_bytes()); // size of image
    put(&mut out, opt + 60, &0x200u32.to_le_bytes()); // size of headers
    put(&mut out, opt + 68, &3u16.to_le_bytes()); // console subsystem
    put(&mut out, opt + 72, &0x10_0000u64.to_le_bytes()); // stack reserve
    put(&mut out, opt + 80, &0x1000u64.to_le_bytes()); // stack commit
    put(&mut out, opt + 88, &0x10_0000u64.to_le_bytes()); // heap reserve
    put(&mut out, opt + 96, &0x1000u64.to_le_bytes()); // heap commit
    put(&mut out, opt + 108, &16u32.to_le_bytes()); // data directories
    let section = opt + 240;
    put(&mut out, section, b".text\0\0\0");
    put(&mut out, section + 8, &0x10u32.to_le_bytes()); // virtual size
    put(&mut out, section + 12, &0x1000u32.to_le_bytes()); // virtual address
    put(&mut out, section + 16, &0x200u32.to_le_bytes()); // raw size
    put(&mut out, section + 20, &0x200u32.to_le_bytes()); // raw pointer
    put(&mut out, section + 36, &0x6000_0020u32.to_le_bytes()); // code, read, execute
    out[0x200] = 0xc3;
    out
}

#[test]
fn versions_become_windows_four_numbers() {
    assert_eq!(numeric_version("0.4.0-alpha.1"), Ok([0, 4, 0, 0]));
    assert_eq!(numeric_version("v1.2.3"), Ok([1, 2, 3, 0]));
    assert_eq!(numeric_version("1.2.3+build.7"), Ok([1, 2, 3, 0]));
    assert!(numeric_version("1.2").is_err());
    assert!(numeric_version("1.2.x").is_err());
    assert!(numeric_version("1.2.70000").is_err());
}

#[test]
fn a_program_without_details_gets_them_and_keeps_its_code() {
    let program = tiny_program();
    assert_eq!(read_product(program.clone()), Ok(None));

    let stamped = stamp(program, &details()).unwrap();
    assert_eq!(
        read_product(stamped.clone()),
        Ok(Some((
            "Axcenity Engine".to_owned(),
            "0.4.0-alpha.1".to_owned()
        )))
    );
    let image = Image::parse(stamped.clone()).unwrap();
    let info = image
        .resource_directory()
        .unwrap()
        .get_version_info()
        .unwrap()
        .unwrap();
    let strings = &info.strings[0].strings;
    assert_eq!(strings.get("FileDescription").unwrap(), "Axcenity Editor");
    assert_eq!(
        strings.get("OriginalFilename").unwrap(),
        "axcenity-editor.exe"
    );
    assert_eq!(info.info.product_version.major, 4);
    // The code is where it was.
    assert_eq!(stamped[0x200], 0xc3);
}

#[test]
fn stamping_again_replaces_the_details() {
    let once = stamp(tiny_program(), &details()).unwrap();
    let mut newer = details();
    newer.version = "0.5.0".to_owned();
    let twice = stamp(once, &newer).unwrap();
    assert_eq!(
        read_product(twice),
        Ok(Some(("Axcenity Engine".to_owned(), "0.5.0".to_owned())))
    );
}

#[test]
fn a_file_that_isnt_a_program_is_refused() {
    assert!(stamp(b"not a program".to_vec(), &details()).is_err());
}
