use std::fs::File;
use std::io::{BufWriter, Result, Write};
use std::path::Path;

const BLOCK: usize = 512;

fn head(name: &[u8], size: u64, mode: u32, kind: u8) -> [u8; BLOCK] {
    let mut head = [0; BLOCK];
    let mut put = |from: usize, bytes: &[u8]| head[from..from + bytes.len()].copy_from_slice(bytes);
    put(0, &name[..name.len().min(100)]);
    put(100, format!("{mode:07o}\0").as_bytes());
    put(108, b"0000000\0");
    put(116, b"0000000\0");
    put(124, format!("{size:011o}\0").as_bytes());
    put(136, b"00000000000\0");
    put(148, b"        ");
    put(156, &[kind]);
    put(257, b"ustar  \0");
    let sum: u32 = head.iter().map(|byte| u32::from(*byte)).sum();
    head[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    head
}

fn fill(to: &mut impl Write, size: u64) -> Result<()> {
    let over = (size % BLOCK as u64) as usize;
    to.write_all(&[0; BLOCK][..(BLOCK - over) % BLOCK])
}

fn entry(to: &mut impl Write, name: &str, size: u64, mode: u32, kind: u8) -> Result<()> {
    let name = name.as_bytes();
    if name.len() > 100 {
        let long = [name, &[0]].concat();
        to.write_all(&head(b"././@LongLink", long.len() as u64, 0o644, b'L'))?;
        to.write_all(&long)?;
        fill(to, long.len() as u64)?;
    }
    to.write_all(&head(name, size, mode, kind))
}

fn folder(to: &mut impl Write, from: &Path, name: &str, program: &Path) -> Result<()> {
    entry(to, &format!("{name}/"), 0, 0o755, b'5')?;
    let mut files = std::fs::read_dir(from)?.collect::<Result<Vec<_>>>()?;
    files.sort_by_key(std::fs::DirEntry::file_name);
    for file in files {
        let (path, own) = (file.path(), file.file_name());
        let own = format!("{name}/{}", own.to_string_lossy());
        if path.is_dir() {
            folder(to, &path, &own, program)?;
            continue;
        }
        let bytes = std::fs::read(&path)?;
        let mode = if path == program { 0o755 } else { 0o644 };
        entry(to, &own, bytes.len() as u64, mode, b'0')?;
        to.write_all(&bytes)?;
        fill(to, bytes.len() as u64)?;
    }
    Ok(())
}

pub fn pack(from: &Path, name: &str, program: &Path, to: &Path) -> Result<()> {
    let mut file = BufWriter::new(File::create(to)?);
    folder(&mut file, from, name, program)?;
    file.write_all(&[0; BLOCK * 2])?;
    file.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_keeps_the_right_to_run() {
        let root = std::env::temp_dir().join(format!("thrust-bundle-{}", std::process::id()));
        let from = root.join("from");
        let deep = "a".repeat(120);
        std::fs::create_dir_all(from.join("data")).unwrap();
        std::fs::write(from.join("Game"), vec![7; 600]).unwrap();
        std::fs::write(from.join("data").join(&deep), "deep").unwrap();
        let file = root.join("game.tar");
        pack(&from, "My Game", &from.join("Game"), &file).unwrap();
        assert_eq!(std::fs::metadata(&file).unwrap().len() % 512, 0);
        let bytes = std::fs::read(&file).unwrap();
        assert!(bytes[512..].starts_with(b"My Game/Game\0") && bytes[612..].starts_with(b"0000755\0"));
        let tar = std::process::Command::new("tar")
            .current_dir(&root)
            .args(["-xf", "game.tar"])
            .status();
        assert!(tar.unwrap().success());
        let (game, own) = (root.join("My Game"), format!("data/{deep}"));
        assert_eq!(std::fs::read(game.join("Game")).unwrap(), vec![7; 600]);
        assert_eq!(std::fs::read_to_string(game.join(own)).unwrap(), "deep");
        std::fs::remove_dir_all(root).unwrap();
    }
}
