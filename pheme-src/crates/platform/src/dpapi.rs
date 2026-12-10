#![allow(unsafe_code)]

use crate::CredentialError;
use windows::Win32::{
	Foundation::{HLOCAL, LocalFree},
	Security::Cryptography::{
		CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
	},
};
use zeroize::Zeroize;

const PREFIX: &str = "pheme-dpapi:v1:";
const ENTROPY: &[u8] = b"pheme.session.dpapi.v1";

pub(crate) fn protect(plaintext: &str) -> Result<String, CredentialError> {
	let mut input = plaintext.as_bytes().to_vec();
	let mut entropy = ENTROPY.to_vec();
	let in_blob = CRYPT_INTEGER_BLOB {
		cbData: u32::try_from(input.len()).map_err(|_| CredentialError::Invalid)?,
		pbData: input.as_mut_ptr(),
	};
	let entropy_blob = CRYPT_INTEGER_BLOB {
		cbData: u32::try_from(entropy.len()).map_err(|_| CredentialError::Invalid)?,
		pbData: entropy.as_mut_ptr(),
	};
	let mut out_blob = CRYPT_INTEGER_BLOB::default();
	// SAFETY: `in_blob` and `entropy_blob` point to valid initialized buffers for the call.
	let ok = unsafe {
		CryptProtectData(
			&in_blob,
			None,
			Some(&entropy_blob),
			None,
			None,
			CRYPTPROTECT_UI_FORBIDDEN,
			&mut out_blob,
		)
	};
	input.zeroize();
	entropy.zeroize();
	if ok.is_err() || out_blob.pbData.is_null() {
		return Err(CredentialError::Unavailable);
	}
	// SAFETY: `CryptProtectData` allocated `out_blob.pbData` of `cbData` bytes via `LocalAlloc`.
	let bytes = unsafe {
		let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
		let encoded = encode_hex(slice);
		let _ = LocalFree(Some(HLOCAL(out_blob.pbData.cast())));
		encoded
	};
	Ok(format!("{PREFIX}{bytes}"))
}

pub(crate) fn unprotect(stored: &str) -> Result<String, CredentialError> {
	let Some(hex) = stored.strip_prefix(PREFIX) else {
		// Seamless upgrade path for existing unprefixed Windows Credential Manager entries.
		return Ok(stored.to_owned());
	};
	let mut cipher = decode_hex(hex).ok_or(CredentialError::Invalid)?;
	let mut entropy = ENTROPY.to_vec();
	let in_blob = CRYPT_INTEGER_BLOB {
		cbData: u32::try_from(cipher.len()).map_err(|_| CredentialError::Invalid)?,
		pbData: cipher.as_mut_ptr(),
	};
	let entropy_blob = CRYPT_INTEGER_BLOB {
		cbData: u32::try_from(entropy.len()).map_err(|_| CredentialError::Invalid)?,
		pbData: entropy.as_mut_ptr(),
	};
	let mut out_blob = CRYPT_INTEGER_BLOB::default();
	// SAFETY: `in_blob` and `entropy_blob` point to valid initialized buffers for the call.
	let ok = unsafe {
		CryptUnprotectData(
			&in_blob,
			None,
			Some(&entropy_blob),
			None,
			None,
			CRYPTPROTECT_UI_FORBIDDEN,
			&mut out_blob,
		)
	};
	cipher.zeroize();
	entropy.zeroize();
	if ok.is_err() || out_blob.pbData.is_null() {
		return Err(CredentialError::Unavailable);
	}
	// SAFETY: `CryptUnprotectData` allocated `out_blob.pbData` of `cbData` bytes via `LocalAlloc`.
	let result = unsafe {
		let slice = std::slice::from_raw_parts_mut(out_blob.pbData, out_blob.cbData as usize);
		let text = std::str::from_utf8(slice).map(str::to_owned);
		slice.zeroize();
		let _ = LocalFree(Some(HLOCAL(out_blob.pbData.cast())));
		text.map_err(|_| CredentialError::Invalid)
	};
	result
}

fn encode_hex(bytes: &[u8]) -> String {
	const HEX: &[u8; 16] = b"0123456789abcdef";
	let mut out = String::with_capacity(bytes.len() * 2);
	for &b in bytes {
		out.push(HEX[(b >> 4) as usize] as char);
		out.push(HEX[(b & 0x0f) as usize] as char);
	}
	out
}

fn decode_hex(hex: &str) -> Option<Vec<u8>> {
	if !hex.len().is_multiple_of(2) {
		return None;
	}
	let bytes = hex.as_bytes();
	let mut out = Vec::with_capacity(bytes.len() / 2);
	for pair in bytes.chunks_exact(2) {
		let hi = (pair[0] as char).to_digit(16)? as u8;
		let lo = (pair[1] as char).to_digit(16)? as u8;
		out.push((hi << 4) | lo);
	}
	Some(out)
}
