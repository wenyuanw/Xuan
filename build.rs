use std::{fs, io::Cursor, path::PathBuf};

// All 12 sizes belong to one Windows icon group. embedinator supplies the
// manifest/version records, and the group below preserves the supplied ICO.
fn append_resource(res: &mut Vec<u8>, kind: u16, id: u16, bytes: &[u8]) {
    res.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    res.extend_from_slice(&32u32.to_le_bytes());
    for value in [
        u16::MAX,
        kind,
        u16::MAX,
        id,
        0,
        0,
        0x1030,
        0x0409,
        0,
        0,
        0,
        0,
    ] {
        res.extend_from_slice(&value.to_le_bytes());
    }
    res.extend_from_slice(bytes);
    res.resize(res.len().next_multiple_of(4), 0);
}

fn toolbar_icon(data: &[u8]) -> Vec<u8> {
    let mut reader = png::Decoder::new(Cursor::new(data)).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!(
        (info.width, info.height, info.color_type, info.bit_depth),
        (96, 96, png::ColorType::Rgba, png::BitDepth::Eight)
    );
    for p in pixels.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        let a = p[3] as u16;
        for c in &mut p[..3] {
            *c = ((*c as u16 * a + 127) / 255) as u8;
        }
    }
    pixels
}

fn main() {
    println!("cargo:rerun-if-changed=assets/xuan.manifest");
    println!("cargo:rerun-if-changed=assets/xuan-a5.ico");
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let manifest = include_str!("assets/xuan.manifest").replace("\r\n", "\n");
    let version = concat!("version=\"", env!("CARGO_PKG_VERSION"), ".0\"");
    assert!(
        manifest
            .lines()
            .any(|line| line.contains("<assemblyIdentity ") && line.contains(version)),
        "Keep the Win32 manifest version in sync with Cargo.toml"
    );
    let mut res = embedinator::ResourceBuilder::from_env()
        .add_string("ProductName", "Xuan")
        .add_string("OriginalFilename", "Xuan.exe")
        .add_string("FileDescription", "Xuan · Photo Viewer")
        .add_manifest(manifest)
        .compile_to_res()
        .data;
    let ico = include_bytes!("assets/xuan-a5.ico");
    assert_eq!(ico[..4], [0, 0, 1, 0]);
    let count = u16::from_le_bytes(ico[4..6].try_into().unwrap());
    let mut group = ico[..6].to_vec();
    let mut brand = None;
    for i in 0..count {
        let start = 6 + i as usize * 16;
        let entry = &ico[start..start + 16];
        let n = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
        let pos = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
        let data = &ico[pos..pos + n];
        let id = 128 + i;
        append_resource(&mut res, 3, id, data); // RT_ICON
        group.extend_from_slice(&entry[..12]);
        group.extend_from_slice(&id.to_le_bytes());
        if entry[0] == 96 {
            brand = Some(toolbar_icon(data));
        }
        if entry[0] == 0 {
            fs::write(out.join("icon.png"), data).unwrap();
        }
    }
    append_resource(&mut res, 14, 1, &group); // RT_GROUP_ICON
    fs::write(out.join("brand.bgra"), brand.expect("96px icon")).unwrap();
    let file = out.join("xuan.res");
    fs::write(&file, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", file.display());
}
