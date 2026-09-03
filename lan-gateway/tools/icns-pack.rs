use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::io::{BufWriter, Write};
use std::path::PathBuf;

const REPRESENTATIONS: [(&[u8; 4], &str); 7] = [
    (b"icp4", "16.png"),
    (b"icp5", "32.png"),
    (b"icp6", "64.png"),
    (b"ic07", "128.png"),
    (b"ic08", "256.png"),
    (b"ic09", "512.png"),
    (b"ic10", "1024.png"),
];

fn required_argument(
    arguments: &mut impl Iterator<Item = OsString>,
    name: &str,
) -> Result<PathBuf, Box<dyn Error>> {
    arguments
        .next()
        .map(PathBuf::from)
        .ok_or_else(|| format!("missing {name}").into())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = env::args_os().skip(1);
    let input_directory = required_argument(&mut arguments, "input directory")?;
    let output = required_argument(&mut arguments, "output path")?;
    if arguments.next().is_some() {
        return Err("unexpected extra argument".into());
    }

    let mut representations = Vec::with_capacity(REPRESENTATIONS.len());
    let mut total_length: u64 = 8;
    for (kind, filename) in REPRESENTATIONS {
        let contents = fs::read(input_directory.join(filename))?;
        total_length = total_length
            .checked_add(8 + contents.len() as u64)
            .ok_or("ICNS file is too large")?;
        representations.push((kind, contents));
    }
    let total_length = u32::try_from(total_length)?;

    let mut writer = BufWriter::new(fs::File::create(output)?);
    writer.write_all(b"icns")?;
    writer.write_all(&total_length.to_be_bytes())?;
    for (kind, contents) in representations {
        let chunk_length = u32::try_from(8 + contents.len())?;
        writer.write_all(kind)?;
        writer.write_all(&chunk_length.to_be_bytes())?;
        writer.write_all(&contents)?;
    }
    writer.flush()?;
    Ok(())
}
