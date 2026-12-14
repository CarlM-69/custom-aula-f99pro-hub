#[cfg(windows)]
#[path = "src/desktop/icon.rs"]
mod icon;

fn main() {
    #[cfg(windows)]
    windows_icon().expect("Failed to embed the AULA Hub icon");
}

#[cfg(windows)]
fn windows_icon() -> std::io::Result<()> {
    use std::{env, fs, path::PathBuf};

    println!("cargo:rerun-if-changed=src/desktop/icon.rs");
    let size = icon::SIZE as usize;
    let rgba = icon::pixels();
    let mask_width = size.div_ceil(32) * 4;
    let pixel_bytes = size * size * 4;
    let mut file = Vec::new();

    // ICO directory followed by a bottom-up 32-bit Windows bitmap.
    file.extend([0, 0, 1, 0, 1, 0, size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
    file.extend(((40 + pixel_bytes + mask_width * size) as u32).to_le_bytes());
    file.extend(22_u32.to_le_bytes());
    file.extend(40_u32.to_le_bytes());
    file.extend((size as u32).to_le_bytes());
    file.extend((size as u32 * 2).to_le_bytes());
    file.extend([1, 0, 32, 0]);
    file.extend([0; 24]);
    for row in rgba.chunks_exact(size * 4).rev() {
        for pixel in row.chunks_exact(4) {
            file.extend([pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
    }
    for row in rgba.chunks_exact(size * 4).rev() {
        let mut mask = vec![0; mask_width];
        for (index, pixel) in row.chunks_exact(4).enumerate() {
            if pixel[3] == 0 {
                mask[index / 8] |= 0x80 >> (index % 8);
            }
        }
        file.extend(mask);
    }

    let path =
        PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory")).join("aula-hub.ico");
    fs::write(&path, file)?;
    winresource::WindowsResource::new()
        .set_icon(&path.to_string_lossy())
        .set("ProductName", "AULA Hub")
        .set("FileDescription", "AULA F99 Pro lighting controller")
        .compile()
}
