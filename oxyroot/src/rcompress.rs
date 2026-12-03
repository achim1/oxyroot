use flate2::read::ZlibDecoder;
#[cfg(feature = "native-compression")]
use lz4::block::decompress_to_buffer as LZ4_decompress_to_buffer;
use std::io::{Read, Write};
#[cfg(feature = "native-compression")]
use xz2::read::XzDecoder;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

// Note: this contains ZL[src][dst] where src and dst are 3 bytes each.
const HEADER_SIZE: usize = 9;

// because each zipped block contains:
// - the size of the input data
// - the size of the compressed data
// where each size is saved on 3 bytes, the maximal size
// of each block can not be bigger than 16Mb.
const K_MAX_COMPRESSED_BLOCK_SIZE: usize = 0xffffff;

#[allow(dead_code)]
#[derive(PartialEq)]
enum Kind {
    #[allow(dead_code)]
    Inherit = -1,
    UseGlobal = 0,
    Zlib = 1,
    Lzma = 2,
    OldCompression = 3,
    LZ4 = 4,
    Zstd = 5,
    UndefinedCompression = 6,
}

// kindOf returns the kind of compression algorithm.
fn kind_of(buf: &[u8]) -> Kind {
    match (buf[0] as char, buf[1] as char) {
        ('Z', 'L') => Kind::Zlib,
        ('X', 'Z') => Kind::Lzma,
        ('L', '4') => Kind::LZ4,
        ('Z', 'S') => Kind::Zstd,
        ('C', 'S') => Kind::OldCompression,

        _ => Kind::UndefinedCompression,
    }
}

pub fn decompress(mut dst: &mut [u8], mut src: &[u8]) -> Result<usize> {
    let invalid = |message| std::io::Error::new(std::io::ErrorKind::InvalidData, message);
    let output_size = dst.len();
    while !dst.is_empty() {
        let mut header = [0u8; HEADER_SIZE];
        src.read_exact(&mut header)?;
        let source_size = u32::from_le_bytes([header[3], header[4], header[5], 0]) as usize;
        let target_size = u32::from_le_bytes([header[6], header[7], header[8], 0]) as usize;
        if source_size == 0
            || target_size == 0
            || source_size > src.len()
            || target_size > dst.len()
        {
            return Err(invalid("Invalid ROOT compression block length").into());
        }
        let (compressed, rest) = src.split_at(source_size);
        let (output, remaining) = dst.split_at_mut(target_size);
        match kind_of(&header) {
            Kind::Zlib => ZlibDecoder::new(compressed).read_exact(output)?,
            #[cfg(feature = "native-compression")]
            Kind::Lzma => XzDecoder::new(compressed).read_exact(output)?,
            #[cfg(feature = "native-compression")]
            Kind::LZ4 => {
                let data = compressed
                    .get(8..)
                    .ok_or_else(|| invalid("Missing ROOT LZ4 checksum"))?;
                let length = LZ4_decompress_to_buffer(data, Some(target_size as i32), output)?;
                if length != target_size {
                    return Err(invalid("Unexpected ROOT LZ4 output length").into());
                }
            }
            _ => return Err(invalid("Unsupported ROOT compression block").into()),
        }
        src = rest;
        dst = remaining;
    }
    Ok(output_size)
}

fn root_compress_algo_level(algo: i32) -> (Kind, i32) {
    let kind = algo / 100;
    let level = algo % 100;
    let kind = match kind {
        0 => Kind::UseGlobal,
        1 => Kind::Zlib,
        2 => Kind::Lzma,
        3 => Kind::OldCompression,
        4 => Kind::LZ4,
        5 => Kind::Zstd,
        _ => Kind::UndefinedCompression,
    };
    (kind, level)
}

pub fn compress(src: Vec<u8>, compression: i32) -> Result<Vec<u8>> {
    let (kind, level) = root_compress_algo_level(compression);
    if kind == Kind::UseGlobal
        || level == 0
        || src.len() < 512
        || src.len() > K_MAX_COMPRESSED_BLOCK_SIZE
    {
        return Ok(src);
    }
    if kind != Kind::Zlib || !(1..=9).contains(&level) {
        return Err(std::io::Error::other("Unsupported ROOT compression setting").into());
    }
    let mut encoder = flate2::write::ZlibEncoder::new(
        vec![0u8; HEADER_SIZE],
        flate2::Compression::new(level as u32),
    );
    encoder.write_all(&src)?;
    let mut compressed = encoder.finish()?;
    if compressed.len() >= src.len() {
        return Ok(src);
    }
    let compressed_size = (compressed.len() - HEADER_SIZE) as u32;
    compressed[..3].copy_from_slice(b"ZL\x08");
    compressed[3..6].copy_from_slice(&compressed_size.to_le_bytes()[..3]);
    compressed[6..9].copy_from_slice(&(src.len() as u32).to_le_bytes()[..3]);
    Ok(compressed)
}
