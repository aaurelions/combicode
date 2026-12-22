//! Reading a file's content if it is text.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// Files with a NUL byte in this many leading bytes are treated as binary.
const BINARY_SNIFF_BYTES: u64 = 8000;

pub enum Contents {
    Text(String),
    Binary,
    NotUtf8,
}

pub fn read(path: &Path) -> io::Result<Contents> {
    let mut file = File::open(path)?;
    let mut bytes = read_head(&mut file)?;
    if is_binary(&bytes) {
        return Ok(Contents::Binary);
    }
    file.read_to_end(&mut bytes)?;
    Ok(String::from_utf8(bytes).map_or(Contents::NotUtf8, Contents::Text))
}

/// The size of a file whose content is not needed, or `None` if it is binary.
pub fn text_size(path: &Path) -> io::Result<Option<usize>> {
    let mut file = File::open(path)?;
    if is_binary(&read_head(&mut file)?) {
        return Ok(None);
    }
    let size = usize::try_from(file.metadata()?.len()).map_err(io::Error::other)?;
    Ok(Some(size))
}

fn read_head(file: &mut File) -> io::Result<Vec<u8>> {
    let mut head = Vec::new();
    file.take(BINARY_SNIFF_BYTES).read_to_end(&mut head)?;
    Ok(head)
}

fn is_binary(head: &[u8]) -> bool {
    head.contains(&0)
}
