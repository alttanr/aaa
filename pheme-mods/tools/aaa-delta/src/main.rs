//! Makes and checks the patch files aaa.exe updates with.
//!
//! A patch is a zstd frame of the new aaa.exe compressed with the previous release's aaa.exe as
//! its reference ("patch from"): everything both versions share costs almost nothing, so the
//! download is roughly the size of what really changed. aaa.exe applies it the same way
//! (`apps/desktop/src/updater.rs`) and then checks the result against SHA256SUMS.txt.
//!
//!   aaa-delta make  <previous.exe> <new.exe> <out.patch>   (also proves the patch rebuilds new.exe)
//!   aaa-delta apply <previous.exe> <file.patch> <out.exe>
use sha2::{Digest, Sha256};
use std::io::{Read, Write};

/// Matches the updater's limit: a 256 MiB window covers the previous aaa.exe as the reference.
const WINDOW_LOG: u32 = 28;
const LEVEL: i32 = 19;

fn make(previous: &[u8], new: &[u8]) -> std::io::Result<Vec<u8>> {
	let mut encoder = zstd::stream::Encoder::with_ref_prefix(Vec::new(), LEVEL, previous)?;
	encoder.long_distance_matching(true)?;
	encoder.window_log(WINDOW_LOG)?;
	encoder.include_checksum(true)?;
	encoder.set_pledged_src_size(Some(new.len() as u64))?;
	encoder.write_all(new)?;
	encoder.finish()
}

fn apply(previous: &[u8], patch: &[u8]) -> std::io::Result<Vec<u8>> {
	let mut decoder = zstd::stream::Decoder::with_ref_prefix(patch, previous)?;
	decoder.window_log_max(WINDOW_LOG)?;
	let mut out = Vec::new();
	decoder.read_to_end(&mut out)?;
	Ok(out)
}

fn hex(bytes: &[u8]) -> String {
	Sha256::digest(bytes)
		.iter()
		.map(|byte| format!("{byte:02x}"))
		.collect()
}

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
		["make", previous, new, out] => (|| -> Result<(), Box<dyn std::error::Error>> {
			let previous = std::fs::read(previous)?;
			let new = std::fs::read(new)?;
			let patch = make(&previous, &new)?;
			if apply(&previous, &patch)? != new {
				return Err("the patch does not rebuild the new file".into());
			}
			std::fs::write(out, &patch)?;
			println!(
				"patch {:.1} MB for a {:.1} MB file; new sha256 {}",
				patch.len() as f64 / 1048576.0,
				new.len() as f64 / 1048576.0,
				hex(&new)
			);
			Ok(())
		})(),
		["apply", previous, patch, out] => (|| -> Result<(), Box<dyn std::error::Error>> {
			let rebuilt = apply(&std::fs::read(previous)?, &std::fs::read(patch)?)?;
			std::fs::write(out, &rebuilt)?;
			println!("rebuilt sha256 {}", hex(&rebuilt));
			Ok(())
		})(),
		_ => Err("usage: aaa-delta make <previous.exe> <new.exe> <out.patch> | apply <previous.exe> <file.patch> <out.exe>".into()),
	};
	if let Err(error) = result {
		eprintln!("aaa-delta: {error}");
		std::process::exit(1);
	}
}
