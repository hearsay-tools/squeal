//! 021 D14: regular files only. The bundle walk skips links and directories.
const BLOCK: usize = 512;

pub struct TarFile<'a> {
    pub path: &'a str,
    pub bytes: &'a [u8],
}

pub fn tar_of(files: &[TarFile<'_>]) -> Result<Vec<u8>, String> {
    let mut out = vec![];
    for file in files {
        out.extend(header(file.path, file.bytes.len())?);
        out.extend_from_slice(file.bytes);
        out.resize(out.len().next_multiple_of(BLOCK), 0);
    }
    out.resize(out.len() + 2 * BLOCK, 0);
    Ok(out)
}

fn header(path: &str, size: usize) -> Result<[u8; BLOCK], String> {
    let (prefix, name) = if path.len() <= 100 {
        ("", path)
    } else {
        path.match_indices('/')
            .take_while(|(i, _)| *i > 0 && *i <= 155)
            .find(|(i, _)| path.len() - i - 1 <= 100)
            .map(|(i, _)| (&path[..i], &path[i + 1..]))
            .ok_or_else(|| format!("tar: the path {path} is too long for ustar"))?
    };
    let mut block = [0; BLOCK];
    block[..name.len()].copy_from_slice(name.as_bytes());
    block[100..124].copy_from_slice(b"0000644\x000000000\x000000000\x00");
    block[124..136].copy_from_slice(&format!("{size:011o}\0").as_bytes()[..12]);
    block[136..148].copy_from_slice(b"00000000000\0");
    block[148..156].fill(b' ');
    block[156] = b'0';
    block[257..265].copy_from_slice(b"ustar\x0000");
    block[345..345 + prefix.len()].copy_from_slice(prefix.as_bytes());
    let sum: u32 = block.iter().map(|&b| u32::from(b)).sum();
    block[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    Ok(block)
}
