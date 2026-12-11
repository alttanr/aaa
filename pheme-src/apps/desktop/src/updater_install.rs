use super::Staged;
use std::{
	collections::HashSet,
	fs,
	io::{Read, Seek, SeekFrom, Write},
	path::{Component, Path, PathBuf},
	process::{Child, Command, Stdio},
	sync::{
		Arc,
		atomic::{AtomicBool, Ordering},
	},
};
const MAX_FILES: usize = 8192;
const MAX_UNPACKED: u64 = 1024 * 1024 * 1024;
const WINDOWS_FILES: &[&str] = &[
	"serein.exe",
	"README.md",
	"LICENSE-MIT",
	"LICENSE-APACHE",
	"THIRD_PARTY_NOTICES.md",
	"docs",
	"licenses",
	"source",
	"install-notifications.ps1",
	"setup.ps1",
];

pub(super) fn flatpak_session() -> bool {
	static FLATPAK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
	*FLATPAK.get_or_init(|| {
		cfg!(target_os = "linux")
			&& (Path::new("/.flatpak-info").is_file() || std::env::var_os("FLATPAK_ID").is_some())
	})
}

pub(super) fn appimage_session() -> bool {
	static APPIMAGE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
	*APPIMAGE.get_or_init(|| {
		cfg!(all(target_os = "linux", target_arch = "x86_64"))
			&& std::env::var_os("APPIMAGE").is_some_and(|p| Path::new(&p).is_absolute())
			&& std::env::var_os("APPDIR").is_some_and(|p| Path::new(&p).is_absolute())
	})
}

/// Nix store paths are read-only and versioned by the user's Nix configuration.
pub(super) fn nix_session() -> bool {
	static NIX: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
	*NIX.get_or_init(|| {
		cfg!(unix)
			&& std::env::current_exe()
				.and_then(fs::canonicalize)
				.is_ok_and(|exe| exe.starts_with("/nix/store"))
	})
}

pub(super) fn linux_package_manager_update_command() -> Option<&'static str> {
	if !cfg!(target_os = "linux") || flatpak_session() || appimage_session() || nix_session() {
		return None;
	}
	if let Ok(content) = fs::read_to_string("/etc/os-release") {
		let mut id = String::new();
		let mut id_like = String::new();
		for line in content.lines() {
			if let Some(val) = line.strip_prefix("ID=") {
				id = val.trim_matches('"').to_ascii_lowercase();
			} else if let Some(val) = line.strip_prefix("ID_LIKE=") {
				id_like = val.trim_matches('"').to_ascii_lowercase();
			}
		}
		if id == "fedora"
			|| id == "rhel"
			|| id == "centos"
			|| id_like.contains("fedora")
			|| id_like.contains("rhel")
		{
			return Some("sudo dnf upgrade serein");
		}
		if id == "ubuntu"
			|| id == "debian"
			|| id == "pop"
			|| id == "linuxmint"
			|| id_like.contains("debian")
			|| id_like.contains("ubuntu")
		{
			return Some("sudo apt update && sudo apt install --only-upgrade serein");
		}
		if id == "arch" || id == "manjaro" || id == "endeavouros" || id_like.contains("arch") {
			return Some("sudo pacman -Syu serein");
		}
		if id.contains("suse") || id_like.contains("suse") {
			return Some("sudo zypper update serein");
		}
	}
	if Path::new("/usr/bin/dnf").is_file() {
		Some("sudo dnf upgrade serein")
	} else if Path::new("/usr/bin/apt").is_file() {
		Some("sudo apt update && sudo apt install --only-upgrade serein")
	} else if Path::new("/usr/bin/pacman").is_file() {
		Some("sudo pacman -Syu serein")
	} else if Path::new("/usr/bin/zypper").is_file() {
		Some("sudo zypper update serein")
	} else {
		None
	}
}

fn appimage_header(header: &[u8]) -> bool {
	header.len() >= 20
		&& header[..7] == *b"\x7fELF\x02\x01\x01"
		&& header[8..11] == *b"AI\x02"
		&& matches!(u16::from_le_bytes([header[16], header[17]]), 2 | 3)
		&& header[18..20] == [62, 0]
}

fn verify_appimage(path: &Path) -> Result<(), String> {
	let mut header = [0; 20];
	let mut file = fs::File::open(path).map_err(|_| "Cannot read the AppImage.")?;
	let metadata = file
		.metadata()
		.map_err(|_| "Cannot inspect the AppImage.")?;
	if !metadata.is_file()
		|| metadata.len() > super::MAX_DOWNLOAD
		|| file.read_exact(&mut header).is_err()
		|| !appimage_header(&header)
	{
		return Err("The update is not a supported x86-64 Type 2 AppImage.".into());
	}
	Ok(())
}

fn installation() -> Result<PathBuf, String> {
	let exe = std::env::current_exe()
		.and_then(fs::canonicalize)
		.map_err(|_| "Cannot locate the installed application.".to_owned())?;
	if nix_session() {
		return Err("Nix installations are updated through Nix.".into());
	}
	if cfg!(target_os = "linux") {
		if !appimage_session() {
			if flatpak_session() {
				return Err(
					"Flatpak updates are managed through its repository or `flatpak update`."
						.into(),
				);
			}
			return Err(
				"Use your package manager to update Serein, or run a release AppImage.".into(),
			);
		}
		let appdir = PathBuf::from(std::env::var_os("APPDIR").ok_or("Missing AppImage mount.")?);
		if fs::canonicalize(appdir.join("usr/bin/serein"))
			.ok()
			.as_ref()
			!= Some(&exe)
		{
			return Err("Run Serein from its AppImage to install updates.".into());
		}
		let image = PathBuf::from(std::env::var_os("APPIMAGE").ok_or("Missing AppImage path.")?);
		let image = fs::canonicalize(image).map_err(|_| "Cannot locate the installed AppImage.")?;
		verify_appimage(&image)?;
		return Ok(image);
	}
	// canonicalize returns extended Windows paths; PowerShell 5.1 expects ordinary drive/UNC paths.
	#[cfg(windows)]
	let exe = {
		let path = exe
			.to_str()
			.ok_or("The installation path cannot be represented by the update helper.")?;
		if let Some(path) = path.strip_prefix(r"\\?\UNC\") {
			PathBuf::from(format!(r"\\{path}"))
		} else if let Some(path) = path.strip_prefix(r"\\?\") {
			PathBuf::from(path)
		} else {
			exe
		}
	};
	// Serein Mods: aaa.exe is a single file that may sit in any folder and have any name; the
	// update replaces just that file.
	if super::AAA && cfg!(windows) {
		return exe
			.parent()
			.map(Path::to_owned)
			.ok_or_else(|| "Cannot locate the folder aaa.exe is in.".to_owned());
	}
	if cfg!(target_os = "macos") {
		let app = exe
			.parent()
			.and_then(Path::parent)
			.and_then(Path::parent)
			.ok_or("Run the installed Serein.app to install updates.")?;
		if exe.file_name().is_none_or(|name| name != "serein")
			|| exe
				.parent()
				.and_then(Path::file_name)
				.is_none_or(|name| name != "MacOS")
			|| app.extension().is_none_or(|extension| extension != "app")
		{
			return Err("Run the installed Serein.app to install updates; source builds cannot replace themselves.".into());
		}
		if app.starts_with("/Volumes") || app.to_string_lossy().contains("/AppTranslocation/") {
			return Err(
				"Move Serein to Applications or another writable folder before updating.".into(),
			);
		}
		Ok(app.to_owned())
	} else if cfg!(windows) {
		let root = exe
			.parent()
			.ok_or("Cannot locate the installed application folder.")?;
		if exe.file_name().is_none_or(|name| name != "serein.exe")
			|| !root.join("THIRD_PARTY_NOTICES.md").is_file()
			|| !root.join("licenses").is_dir()
		{
			return Err("Run Serein from an extracted release package to install updates; source builds cannot replace themselves.".into());
		}
		Ok(root.to_owned())
	} else {
		Err("Use your package manager to update Serein on Linux.".into())
	}
}

/// Serein Mods (aaa): rebuilds the new aaa.exe from the running one and the downloaded patch
/// (`package.zip` in the stage, already checked against SHA256SUMS.txt) and stages it as
/// `package/<running file name>`, where the install helper takes it from. Nothing is staged
/// unless the rebuilt file has the release's exact checksum.
pub(super) fn apply_patch(
	directory: &Path,
	base: &[u8],
	expected: &[u8; 32],
) -> Result<Vec<u8>, String> {
	let download = directory.join("package.zip");
	let patch = fs::read(&download).map_err(|_| "Cannot read the downloaded patch.".to_owned())?;
	let rebuilt = rebuild(base, &patch, expected)?;
	fs::remove_file(&download).map_err(|_| "Cannot clean the applied patch.".to_owned())?;
	Ok(rebuilt)
}

/// Serein Mods (aaa): the running aaa.exe's bytes, the base of the first patch.
pub(super) fn read_running() -> Result<Vec<u8>, String> {
	std::env::current_exe()
		.and_then(fs::read)
		.map_err(|_| "Cannot read the running aaa.exe.".to_owned())
}

/// Serein Mods (aaa): stages a rebuilt aaa.exe as `package/<running file name>`.
pub(super) fn stage_rebuilt(directory: &Path, rebuilt: &[u8]) -> Result<(), String> {
	let destination = directory.join("package");
	fs::create_dir(&destination).map_err(|_| "Cannot create update staging storage.".to_owned())?;
	let mut file = fs::File::create(destination.join(aaa_exe_name()?))
		.map_err(|_| "Cannot save the patched aaa.exe.".to_owned())?;
	file.write_all(rebuilt)
		.and_then(|()| file.sync_all())
		.map_err(|_| "Cannot save the patched aaa.exe.".to_owned())
}

/// Serein Mods (aaa): `patch` applied to `base`, accepted only with the expected checksum.
fn rebuild(base: &[u8], patch: &[u8], expected: &[u8; 32]) -> Result<Vec<u8>, String> {
	use sha2::{Digest, Sha256};
	let mut decoder = zstd::stream::Decoder::with_ref_prefix(patch, base)
		.map_err(|_| "The patch cannot be read.".to_owned())?;
	// The same window the patch was made with (serein-mods/tools/aaa-delta).
	decoder
		.window_log_max(28)
		.map_err(|_| "The patch cannot be read.".to_owned())?;
	let mut rebuilt = Vec::new();
	(&mut decoder)
		.take(MAX_UNPACKED + 1)
		.read_to_end(&mut rebuilt)
		.map_err(|_| "The patch does not fit this aaa.exe.".to_owned())?;
	if rebuilt.len() as u64 > MAX_UNPACKED || Sha256::digest(&rebuilt).as_slice() != expected {
		return Err("The patched aaa.exe does not match the release.".into());
	}
	Ok(rebuilt)
}

/// Serein Mods (aaa): removes what a failed patch attempt left, before the full download.
pub(super) fn discard_patch(directory: &Path) -> Result<(), String> {
	for (path, folder) in [
		(directory.join("package.zip"), false),
		(directory.join("package"), true),
	] {
		let removed = if folder {
			fs::remove_dir_all(&path)
		} else {
			fs::remove_file(&path)
		};
		match removed {
			Ok(()) => {}
			Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
			Err(_) => return Err("Could not discard the partial update.".into()),
		}
	}
	Ok(())
}

/// Serein Mods: the running aaa.exe's file name, which the update keeps (it may be renamed).
fn aaa_exe_name() -> Result<String, String> {
	std::env::current_exe()
		.ok()
		.and_then(|exe| exe.file_name()?.to_str().map(str::to_owned))
		.filter(|name| {
			name.to_ascii_lowercase().ends_with(".exe")
				&& !name.contains(['/', '\\', ':'])
				&& name.len() <= 200
		})
		.ok_or_else(|| "Cannot read aaa.exe's file name.".to_owned())
}

const LOCK_FILE: &str = ".serein-update.lock";
const STAGE_PREFIX: &str = ".serein-update-";
/// Keeps this process's own update work apart; the lock file does so between processes.
static STORAGE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Serein Mods: exclusive use of the update storage in one folder. Its lock file is needed only
/// while this is held and is removed with it, so no update leaves it behind.
struct StorageLock {
	path: PathBuf,
	file: Option<fs::File>,
	_storage: std::sync::MutexGuard<'static, ()>,
}
impl StorageLock {
	fn acquire(parent: &Path) -> Result<Self, String> {
		let storage = STORAGE
			.lock()
			.unwrap_or_else(std::sync::PoisonError::into_inner);
		let path = parent.join(LOCK_FILE);
		if fs::symlink_metadata(&path).is_ok_and(|metadata| !metadata.is_file()) {
			return Err("Unexpected update lock file.".into());
		}
		let file = fs::OpenOptions::new()
			.read(true)
			.write(true)
			.create(true)
			.truncate(false)
			.open(&path)
			.map_err(|_| "The installation folder is not writable.".to_owned())?;
		file.try_lock()
			.map_err(|_| "Another Serein instance is preparing update storage.".to_owned())?;
		Ok(Self {
			path,
			file: Some(file),
			_storage: storage,
		})
	}
}
impl Drop for StorageLock {
	fn drop(&mut self) {
		// Removed while still locked, so no other process can lock the file being removed.
		if fs::remove_file(&self.path).is_err() {
			drop(self.file.take());
			let _ = fs::remove_file(&self.path);
		}
	}
}

/// The process a stage's folder name says it belongs to.
fn stage_owner(name: &str) -> Option<u32> {
	name.strip_prefix(STAGE_PREFIX)
		.and_then(|pid| pid.parse::<u32>().ok())
		.filter(|pid| *pid > 0)
}

/// Whether a stage's install helper is still running.
fn helper_alive(stage: &Path) -> bool {
	fs::read_to_string(stage.join("helper-ready"))
		.ok()
		.filter(|s| s.len() <= 16)
		.and_then(|s| s.trim().parse::<u32>().ok())
		.is_some_and(process_alive)
}

/// Serein Mods (aaa): whether an interrupted stage holds nothing still needed: the program it
/// was replacing is in place, so its backup is only a spare.
fn backup_unneeded(parent: &Path, stage: &Path) -> bool {
	let previous = stage.join("previous");
	if fs::read_dir(&previous).map_or(true, |mut entries| entries.next().is_none()) {
		return true;
	}
	fs::read(stage.join("plan.json"))
		.ok()
		.and_then(|plan| serde_json::from_slice::<serde_json::Value>(&plan).ok())
		.and_then(|plan| {
			let name = plan.get("exe")?.as_str()?;
			(!name.is_empty() && !name.contains(['/', '\\', ':'])).then(|| parent.join(name))
		})
		.is_some_and(|exe| exe.is_file())
}

/// Serein Mods (aaa): removes what earlier updates left beside the program: an old lock file,
/// and the stages of updates that a crash or shutdown interrupted.
pub(super) fn sweep_leftovers() {
	if let Ok(parent) = installation() {
		sweep(&parent);
	}
}
fn sweep(parent: &Path) {
	let Ok(entries) = fs::read_dir(parent) else {
		return;
	};
	let found: Vec<_> = entries
		.take(16_384)
		.flatten()
		.filter(|entry| {
			let name = entry.file_name();
			let name = name.to_string_lossy();
			name == LOCK_FILE || stage_owner(&name).is_some()
		})
		.collect();
	if found.is_empty() {
		return;
	}
	let Ok(_lock) = StorageLock::acquire(parent) else {
		return;
	};
	for entry in found {
		let stage = entry.path();
		let Some(pid) = stage_owner(&entry.file_name().to_string_lossy()) else {
			continue;
		};
		// This process's own stage is the update it is working on now.
		if pid == std::process::id()
			|| !entry.file_type().is_ok_and(|kind| kind.is_dir())
			|| fs::read(stage.join("owner")).ok().as_deref() != Some(b"serein-updater-v1")
			|| helper_alive(&stage)
			|| process_alive(pid)
			|| !(stage.join("installed").is_file() || backup_unneeded(parent, &stage))
		{
			continue;
		}
		cleanup(&stage);
	}
}

pub(super) fn create_stage() -> Result<Staged, String> {
	let installation = installation()?;
	let parent = if cfg!(any(target_os = "macos", target_os = "linux")) {
		installation
			.parent()
			.ok_or("Cannot locate the application folder.")?
	} else {
		installation.as_path()
	};
	let _lock = StorageLock::acquire(parent)?;
	// One bounded staging directory per installation; discard leftovers only after their owner exits.
	let mut count = 0;
	for entry in
		fs::read_dir(parent).map_err(|_| "Cannot read the installation folder.".to_owned())?
	{
		count += 1;
		if count > 16_384 {
			return Err("The installation folder contains too many entries. Move Serein into its own folder.".into());
		}
		let entry = entry.map_err(|_| "Cannot inspect update storage.".to_owned())?;
		let name = entry.file_name();
		let name = name.to_string_lossy();
		let Some(pid) = stage_owner(&name) else {
			continue;
		};
		if !entry
			.file_type()
			.map_err(|_| "Cannot inspect update storage.".to_owned())?
			.is_dir()
		{
			return Err("An unexpected file is occupying update storage.".into());
		}
		if helper_alive(&entry.path()) || (pid != std::process::id() && process_alive(pid)) {
			return Err(
				"Another Serein instance is preparing an update. Close it and try again.".into(),
			);
		}
		if fs::read(entry.path().join("owner")).ok().as_deref() != Some(b"serein-updater-v1") {
			return Err(
				"An unrecognized directory occupies update storage; move it before trying again."
					.into(),
			);
		}
		let installed = entry.path().join("installed").is_file()
			|| (super::AAA && cfg!(windows) && backup_unneeded(parent, &entry.path()));
		if !installed
			&& (entry.path().join("previous.app").exists()
				|| entry.path().join("previous").exists()
				|| entry.path().join("failed.app").exists()
				|| entry.path().join("previous.AppImage").exists())
		{
			return Err(format!(
				"An interrupted update needs recovery before continuing. Its backup is in {}.",
				entry.path().display()
			));
		}
		cleanup(&entry.path());
		if entry.path().exists() {
			return Err(
				"Cannot remove an unfinished update. Check installation folder permissions.".into(),
			);
		}
	}
	let directory = parent.join(format!("{STAGE_PREFIX}{}", std::process::id()));
	let builder = fs::DirBuilder::new();
	#[cfg(unix)]
	let mut builder = builder;
	#[cfg(unix)]
	{
		use std::os::unix::fs::DirBuilderExt;
		builder.mode(0o700);
	}
	builder.create(&directory).map_err(|_| "The installation folder is not writable. Move Serein to a writable folder and try again.".to_owned())?;
	fs::write(directory.join("owner"), b"serein-updater-v1")
		.map_err(|_| "Cannot mark update storage ownership.".to_owned())?;
	Ok(Staged {
		directory,
		installation,
	})
}
fn process_alive(pid: u32) -> bool {
	#[cfg(unix)]
	{
		Command::new("/bin/kill")
			.args(["-0", &pid.to_string()])
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.status()
			.is_ok_and(|status| status.success())
	}
	#[cfg(windows)]
	{
		powershell()
			.args([
				"-NoProfile",
				"-NonInteractive",
				"-Command",
				&format!(
					"if (Get-Process -Id {pid} -ErrorAction SilentlyContinue) {{ exit 0 }} else {{ exit 1 }}"
				),
			])
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.status()
			.is_ok_and(|status| status.success())
	}
	#[cfg(not(any(unix, windows)))]
	{
		let _ = pid;
		true
	}
}
pub(super) fn cleanup(directory: &Path) {
	let Ok(entries) = fs::read_dir(directory) else {
		return;
	};
	for entry in entries {
		let Ok(entry) = entry else { return };
		let name = entry.file_name();
		if matches!(name.to_str(), Some("owner" | "installed")) {
			continue;
		}
		let result = entry.file_type().and_then(|kind| {
			if kind.is_dir() {
				fs::remove_dir_all(entry.path())
			} else {
				fs::remove_file(entry.path())
			}
		});
		if result.is_err() {
			return;
		}
	}
	let has_leftovers = fs::read_dir(directory).map_or(true, |mut entries| {
		entries.any(|entry| {
			entry.is_err()
				|| entry.is_ok_and(|entry| {
					!matches!(entry.file_name().to_str(), Some("owner" | "installed"))
				})
		})
	});
	if has_leftovers {
		return;
	}
	match fs::remove_file(directory.join("installed")) {
		Ok(()) => {}
		Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
		Err(_) => return,
	}
	let owner = directory.join("owner");
	match fs::remove_file(&owner) {
		Ok(()) => {}
		Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
		Err(_) => return,
	}
	if fs::remove_dir(directory).is_err() {
		let _ = fs::write(owner, b"serein-updater-v1");
	}
}

fn safe_path(name: &str) -> Result<PathBuf, String> {
	if name.is_empty()
		|| name.len() > 1024
		|| name.contains('\\')
		|| name.chars().any(|c| c.is_control())
	{
		return Err("The update archive contains an invalid path.".into());
	}
	let path = Path::new(name);
	for part in path.components() {
		let Component::Normal(part) = part else {
			return Err("The update archive contains a path outside its package.".into());
		};
		let part = part
			.to_str()
			.ok_or("The update archive contains a non-Unicode path.")?;
		let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
		if part.ends_with([' ', '.'])
			|| part.chars().any(|c| ":<>\"|?*".contains(c))
			|| matches!(
				stem.as_str(),
				"CON"
					| "CONIN$"
					| "CONOUT$"
					| "PRN"
					| "AUX"
					| "NUL"
					| "COM¹"
					| "COM²"
					| "COM³"
					| "LPT¹"
					| "LPT²"
					| "LPT³"
					| "COM1"
					| "COM2"
					| "COM3"
					| "COM4"
					| "COM5"
					| "COM6"
					| "COM7"
					| "COM8"
					| "COM9"
					| "LPT1"
					| "LPT2"
					| "LPT3"
					| "LPT4"
					| "LPT5"
					| "LPT6"
					| "LPT7"
					| "LPT8"
					| "LPT9"
			) {
			return Err("The update archive contains an unsafe filename.".into());
		}
	}
	Ok(path.to_owned())
}

// Bound the ZIP directory before ZipArchive allocates its entry table. Release archives fit ZIP32.
fn preflight_zip(file: &mut (impl Read + Seek)) -> Result<u64, String> {
	let invalid = || "The update ZIP directory is invalid or exceeds its limits.".to_owned();
	let length = file.seek(SeekFrom::End(0)).map_err(|_| invalid())?;
	let tail_len = length.min(65_557) as usize;
	if tail_len < 22 {
		return Err(invalid());
	}
	file.seek(SeekFrom::End(-(tail_len as i64)))
		.map_err(|_| invalid())?;
	let mut tail = vec![0; tail_len];
	file.read_exact(&mut tail).map_err(|_| invalid())?;
	let offset = (0..=tail_len - 22)
		.rev()
		.find(|&offset| {
			tail[offset..].starts_with(b"PK\x05\x06")
				&& offset + 22 + u16::from_le_bytes([tail[offset + 20], tail[offset + 21]]) as usize
					== tail_len
		})
		.ok_or_else(invalid)?;
	let end = &tail[offset..];
	let u16_at = |i| u16::from_le_bytes([end[i], end[i + 1]]);
	let u32_at = |i| u32::from_le_bytes([end[i], end[i + 1], end[i + 2], end[i + 3]]);
	let count = u16_at(10) as usize;
	let size = u32_at(12) as u64;
	let start = u32_at(16) as u64;
	if u16_at(4) != 0
		|| u16_at(6) != 0
		|| u16_at(8) as usize != count
		|| count == 0
		|| count > MAX_FILES
		|| size > 4 * 1024 * 1024
		|| start + size != length - tail_len as u64 + offset as u64
	{
		return Err(invalid());
	}
	file.seek(SeekFrom::Start(start)).map_err(|_| invalid())?;
	let mut directory = vec![0; size as usize];
	file.read_exact(&mut directory).map_err(|_| invalid())?;
	if directory
		.windows(4)
		.chain(end[22..].windows(4))
		.any(|bytes| bytes == b"PK\x05\x06")
	{
		return Err(invalid());
	}
	let mut position = 0_usize;
	for _ in 0..count {
		let header = directory.get(position..position + 46).ok_or_else(invalid)?;
		if !header.starts_with(b"PK\x01\x02") {
			return Err(invalid());
		}
		let name = u16::from_le_bytes([header[28], header[29]]) as usize;
		let extra = u16::from_le_bytes([header[30], header[31]]) as usize;
		let comment = u16::from_le_bytes([header[32], header[33]]) as usize;
		if name > 1024
			|| header[34..36] != [0, 0]
			|| header[20..24] == [255; 4]
			|| header[24..28] == [255; 4]
			|| header[42..46] == [255; 4]
		{
			return Err(invalid());
		}
		let extras = directory
			.get(position + 46 + name..position + 46 + name + extra)
			.ok_or_else(invalid)?;
		let mut remaining = extras;
		while !remaining.is_empty() {
			if remaining.len() < 4 {
				return Err(invalid());
			}
			if remaining[..2] == [1, 0] {
				return Err(invalid());
			}
			let bytes = u16::from_le_bytes([remaining[2], remaining[3]]) as usize;
			remaining = remaining.get(4 + bytes..).ok_or_else(invalid)?;
		}
		position = position
			.checked_add(46 + name + extra + comment)
			.ok_or_else(invalid)?;
		if position > directory.len() {
			return Err(invalid());
		}
	}
	if position != directory.len() {
		return Err(invalid());
	}
	file.seek(SeekFrom::Start(0)).map_err(|_| invalid())?;
	Ok(start)
}

// ZipArchive retries older footer signatures on malformed metadata. Hide payload bytes while
// it discovers metadata so a forged footer inside compressed data cannot bypass preflight.
struct MetadataReader<R> {
	file: R,
	directory_start: u64,
	reading_metadata: Arc<AtomicBool>,
}
impl<R: Read + Seek> Read for MetadataReader<R> {
	fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
		if self.reading_metadata.load(Ordering::Relaxed) {
			let position = self.file.stream_position()?;
			if position < self.directory_start {
				let count = buffer.len().min((self.directory_start - position) as usize);
				buffer[..count].fill(0);
				self.file.seek(SeekFrom::Current(count as i64))?;
				return Ok(count);
			}
		}
		self.file.read(buffer)
	}
}
impl<R: Seek> Seek for MetadataReader<R> {
	fn seek(&mut self, position: SeekFrom) -> std::io::Result<u64> {
		self.file.seek(position)
	}
}

pub(super) fn unpack(
	directory: &Path,
	installed: &Path,
	cancel: &AtomicBool,
) -> Result<(), String> {
	if cfg!(target_os = "linux") {
		if cancel.load(Ordering::Relaxed) {
			return Err("Update cancelled.".into());
		}
		let download = directory.join("package.zip");
		verify_appimage(&download)?;
		#[cfg(unix)]
		{
			use std::os::unix::fs::PermissionsExt;
			fs::set_permissions(&download, fs::Permissions::from_mode(0o755))
				.map_err(|_| "Cannot make the AppImage executable.")?;
		}
		fs::rename(download, directory.join("package.AppImage"))
			.map_err(|_| "Cannot stage the AppImage.")?;
		return Ok(());
	}
	let mut archive = fs::File::open(directory.join("package.zip"))
		.map_err(|_| "Cannot read the downloaded update.".to_owned())?;
	let directory_start = preflight_zip(&mut archive)?;
	let reading_metadata = Arc::new(AtomicBool::new(true));
	let guarded = MetadataReader {
		file: archive,
		directory_start,
		reading_metadata: Arc::clone(&reading_metadata),
	};
	let mut archive = zip::ZipArchive::with_config(
		zip::read::Config {
			archive_offset: zip::read::ArchiveOffset::Known(0),
		},
		guarded,
	)
	.map_err(|_| "The update is not a valid ZIP package.".to_owned())?;
	reading_metadata.store(false, Ordering::Relaxed);
	if archive.len() > MAX_FILES {
		return Err("The update archive contains too many files.".into());
	}
	let destination = directory.join("package");
	fs::create_dir(&destination).map_err(|_| "Cannot create update staging storage.".to_owned())?;
	let mut paths = HashSet::new();
	let mut total = 0_u64;
	for index in 0..archive.len() {
		if cancel.load(Ordering::Relaxed) {
			return Err("Update cancelled.".into());
		}
		let mut entry = archive
			.by_index(index)
			.map_err(|_| "Cannot read an update archive entry.".to_owned())?;
		let name = entry
			.name()
			.map_err(|_| "The update archive has an invalid filename.".to_owned())?;
		let path = safe_path(&name)?;
		if entry.encrypted()
			|| entry.is_symlink()
			|| entry
				.unix_mode()
				.is_some_and(|mode| !matches!(mode & 0o170000, 0 | 0o100000 | 0o040000))
		{
			return Err(
				"Encrypted files, links and special files are not allowed in updates.".into(),
			);
		}
		if !paths.insert(path.to_string_lossy().to_lowercase()) {
			return Err("The update archive contains duplicate filenames.".into());
		}
		total = total
			.checked_add(entry.size())
			.ok_or("Update size overflow.")?;
		if total > MAX_UNPACKED {
			return Err("The update archive exceeds its extracted size limit.".into());
		}
		// ditto resource-fork metadata is not executable bundle content.
		if path.starts_with("__MACOSX") {
			continue;
		}
		let top = path
			.components()
			.next()
			.and_then(|p| p.as_os_str().to_str())
			.ok_or("Invalid package path.")?;
		if super::AAA && cfg!(windows) {
			// Serein Mods: an aaa package holds aaa.exe (pheme.exe from 1.2.0) and nothing else.
			if path != Path::new("aaa.exe") && path != Path::new("pheme.exe") {
				return Err("The update contains unexpected package content.".into());
			}
		} else if cfg!(target_os = "macos") {
			if top != "Serein.app" && !WINDOWS_FILES.contains(&top) {
				return Err("The update contains unexpected package content.".into());
			}
		} else if !WINDOWS_FILES.contains(&top) {
			return Err("The update contains unexpected package content.".into());
		}
		let target = destination.join(&path);
		if entry.is_dir() {
			fs::create_dir_all(&target)
				.map_err(|_| "Cannot create update directories.".to_owned())?;
			continue;
		}
		if let Some(parent) = target.parent() {
			fs::create_dir_all(parent)
				.map_err(|_| "Cannot create update directories.".to_owned())?;
		}
		let expected = entry.size();
		let mode = entry.unix_mode();
		let mut file = fs::OpenOptions::new()
			.write(true)
			.create_new(true)
			.open(&target)
			.map_err(|_| "Cannot create an update file.".to_owned())?;
		let mut copied = 0_u64;
		let mut buffer = [0_u8; 64 * 1024];
		loop {
			if cancel.load(Ordering::Relaxed) {
				return Err("Update cancelled.".into());
			}
			let read = entry
				.read(&mut buffer)
				.map_err(|_| "The update archive is corrupt.".to_owned())?;
			if read == 0 {
				break;
			}
			copied = copied
				.checked_add(read as u64)
				.ok_or("Update size overflow.")?;
			if copied > expected {
				return Err("An update file exceeds its declared size.".into());
			}
			file.write_all(&buffer[..read])
				.map_err(|_| "Cannot extract the update. Check available disk space.".to_owned())?;
		}
		if copied != expected {
			return Err("An update file is incomplete.".into());
		}
		file.sync_all()
			.map_err(|_| "Cannot save the extracted update.".to_owned())?;
		#[cfg(unix)]
		{
			use std::os::unix::fs::PermissionsExt;
			fs::set_permissions(
				&target,
				fs::Permissions::from_mode(if mode.is_some_and(|m| m & 0o111 != 0) {
					0o755
				} else {
					0o644
				}),
			)
			.map_err(|_| "Cannot set update file permissions.".to_owned())?;
		}
		#[cfg(not(unix))]
		{
			let _ = mode;
		}
	}
	if super::AAA && cfg!(windows) {
		// Serein Mods: the aaa package is aaa.exe or pheme.exe alone; it takes the running
		// file's name.
		let exe = ["pheme.exe", "aaa.exe"]
			.into_iter()
			.map(|name| destination.join(name))
			.find(|exe| exe.is_file())
			.ok_or("The update does not contain pheme.exe.")?;
		let exe_name = exe.file_name().map(|name| name.to_owned());
		let name = aaa_exe_name()?;
		if exe_name.as_deref() != Some(std::ffi::OsStr::new(&name)) {
			fs::rename(&exe, destination.join(&name))
				.map_err(|_| "Cannot stage the new aaa.exe.".to_owned())?;
		}
	} else if cfg!(target_os = "macos") {
		if !destination
			.join("Serein.app/Contents/MacOS/serein")
			.is_file()
		{
			return Err("The update does not contain Serein.app.".into());
		}
		verify_mac(&destination.join("Serein.app"), installed)?;
	} else if !destination.join("serein.exe").is_file()
		|| !destination.join("licenses").is_dir()
		|| !destination.join("THIRD_PARTY_NOTICES.md").is_file()
	{
		return Err("The update is missing its executable or bundled notices.".into());
	}
	fs::remove_file(directory.join("package.zip"))
		.map_err(|_| "Cannot clean the verified update archive.".to_owned())?;
	Ok(())
}
fn verify_mac(candidate: &Path, installed: &Path) -> Result<(), String> {
	if !cfg!(target_os = "macos") {
		return Ok(());
	}
	let status = Command::new("/usr/bin/codesign")
		.args(["--verify", "--deep", "--strict"])
		.arg(candidate)
		.stdout(Stdio::null())
		.stderr(Stdio::null())
		.status()
		.map_err(|_| "Cannot verify the update's code signature.".to_owned())?;
	if !status.success() {
		return Err("The update's macOS signature is invalid.".into());
	}
	fn identity(app: &Path) -> Result<(String, String), String> {
		let output = Command::new("/usr/bin/codesign")
			.args(["-d", "--verbose=4"])
			.arg(app)
			.output()
			.map_err(|_| "Cannot inspect the application signing identity.".to_owned())?;
		if !output.status.success() || output.stderr.len() > 64 * 1024 {
			return Err("Cannot inspect the application signing identity.".into());
		}
		let text = String::from_utf8_lossy(&output.stderr);
		let team = text
			.lines()
			.find_map(|line| line.strip_prefix("TeamIdentifier="))
			.filter(|team| team.len() == 10 && team.bytes().all(|b| b.is_ascii_alphanumeric()))
			.ok_or("In-app installation requires a Developer ID signed release of Serein.")?;
		let identifier = text
			.lines()
			.find_map(|line| line.strip_prefix("Identifier="))
			.ok_or("The update has no bundle signing identifier.")?;
		Ok((team.into(), identifier.into()))
	}
	let old = identity(installed)?;
	let new = identity(candidate)?;
	if old != new || new.1 != "cz.viceverse.serein" {
		return Err("The update was not signed by this Serein publisher.".into());
	}
	let status = Command::new("/usr/sbin/spctl")
		.args(["--assess", "--type", "execute"])
		.arg(candidate)
		.stdout(Stdio::null())
		.stderr(Stdio::null())
		.status()
		.map_err(|_| "Cannot assess the update with macOS Gatekeeper.".to_owned())?;
	if !status.success() {
		return Err("macOS Gatekeeper did not accept the update.".into());
	}
	Ok(())
}

pub(super) struct Prepared {
	pub(super) marker: PathBuf,
	child: Child,
}
impl Prepared {
	pub(super) fn stop(mut self) {
		let _ = self.child.kill();
		let _ = self.child.wait();
	}
}
pub(super) fn prepare_restart(
	directory: &Path,
	installation: &Path,
	version: Option<&str>,
) -> Result<Prepared, String> {
	let mut nonce = [0_u8; 8];
	getrandom::fill(&mut nonce)
		.map_err(|_| "Cannot create a unique restart handoff.".to_owned())?;
	let marker = directory.join(format!("commit-{:016x}", u64::from_ne_bytes(nonce)));
	let ready = directory.join("helper-ready");
	match fs::remove_file(&ready) {
		Ok(()) => {}
		Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
		Err(_) => return Err("Cannot reset the update handoff.".into()),
	}
	#[cfg(target_os = "macos")]
	let _ = version;
	#[cfg(target_os = "macos")]
	let mut child = {
		verify_mac(&directory.join("package/Serein.app"), installation)?;
		let script = directory.join("install.sh");
		fs::write(&script, MAC_HELPER)
			.map_err(|_| "Cannot prepare the update helper.".to_owned())?;
		Command::new("/bin/sh")
			.arg(&script)
			.arg(directory)
			.arg(installation)
			.arg(std::process::id().to_string())
			.arg(&marker)
			.current_dir("/")
			.stdin(Stdio::null())
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.spawn()
			.map_err(|_| "Cannot start the update helper.".to_owned())?
	};
	#[cfg(target_os = "linux")]
	let mut child = {
		let _ = version;
		if self::installation()?.as_path() != installation {
			return Err("The installed AppImage moved; restart before updating.".into());
		}
		verify_appimage(&directory.join("package.AppImage"))?;
		let script = directory.join("install.sh");
		fs::write(&script, LINUX_HELPER).map_err(|_| "Cannot prepare the update helper.")?;
		Command::new("/bin/sh")
			.env_remove("LD_LIBRARY_PATH")
			.env_remove("LD_PRELOAD")
			.arg(&script)
			.arg(directory)
			.arg(installation)
			.arg(std::process::id().to_string())
			.arg(&marker)
			.current_dir("/")
			.stdin(Stdio::null())
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.spawn()
			.map_err(|_| "Cannot start the update helper.")?
	};
	#[cfg(windows)]
	let mut child = {
		let script = directory.join("install.ps1");
		fs::write(
			&script,
			if super::AAA {
				AAA_HELPER
			} else {
				WINDOWS_HELPER
			},
		)
		.map_err(|_| "Cannot prepare the update helper.".to_owned())?;
		let plan = if super::AAA {
			let name = aaa_exe_name()?;
			if !directory.join("package").join(&name).is_file() {
				return Err("The staged aaa.exe is missing.".into());
			}
			serde_json::json!({
				"installation": installation,
				"parent": std::process::id(),
				"exe": name,
				"marker": marker,
			})
		} else {
			serde_json::json!({
				"installation": installation,
				"parent": std::process::id(),
				"files": WINDOWS_FILES,
				"marker": marker,
				"version": version,
			})
		};
		fs::write(
			directory.join("plan.json"),
			serde_json::to_vec(&plan).map_err(|_| "Cannot encode the update plan.".to_owned())?,
		)
		.map_err(|_| "Cannot save the update plan.".to_owned())?;
		powershell()
			.args([
				"-NoProfile",
				"-NonInteractive",
				"-ExecutionPolicy",
				"Bypass",
				"-File",
			])
			.arg(&script)
			.current_dir(std::env::temp_dir())
			.stdin(Stdio::null())
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.spawn()
			.map_err(|_| "Cannot start the update helper.".to_owned())?
	};
	#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
	{
		let _ = (installation, marker, version);
		Err("In-app installation is unsupported on this platform.".into())
	}
	#[cfg(any(target_os = "macos", target_os = "linux", windows))]
	{
		// Serein Mods: aaa prepares in the background, so a cold PowerShell start may take longer.
		for _ in 0..if super::AAA { 1000 } else { 200 } {
			if ready.is_file() {
				return Ok(Prepared { marker, child });
			}
			std::thread::sleep(std::time::Duration::from_millis(10));
		}
		let _ = child.kill();
		let _ = child.wait();
		Err("The update helper did not start. Serein will remain open.".into())
	}
}

#[cfg(windows)]
fn powershell() -> Command {
	use std::os::windows::process::CommandExt;
	let root = std::env::var_os("SystemRoot")
		.map(PathBuf::from)
		.unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
	let mut command = Command::new(root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"));
	command.creation_flags(0x0800_0000);
	command
}

#[cfg(target_os = "macos")]
const MAC_HELPER: &str = r#"#!/bin/sh
set -eu
stage=$1
installed=$2
parent=$3
commit=$4
printf '%s\n' "$$" > "$stage/helper-ready"
count=0
while [ ! -f "$commit" ]; do
  if ! /bin/kill -0 "$parent" 2>/dev/null; then
    [ -f "$commit" ] && break
    exit 0
  fi
  /bin/sleep 1
done
count=0
while /bin/kill -0 "$parent" 2>/dev/null; do
  count=$((count + 1)); [ "$count" -lt 120 ] || exit 0
  /bin/sleep 1
done
backup="$stage/previous.app"
if ! /bin/mv "$installed" "$backup"; then
  /usr/bin/open "$installed" || true
  exit 1
fi
if ! /bin/mv "$stage/package/Serein.app" "$installed"; then
  /bin/mv "$backup" "$installed"
  /usr/bin/open "$installed" || true
  exit 1
fi
if ! /usr/bin/open "$installed"; then
  /bin/mv "$installed" "$stage/failed.app"
  /bin/mv "$backup" "$installed"
  /usr/bin/open "$installed" || true
  exit 1
fi
/bin/rm -rf "$stage"
"#;

#[cfg(target_os = "linux")]
const LINUX_HELPER: &str = include_str!("updater_linux.sh");

/// Serein Mods: aaa's install helper. It waits, hidden, until aaa exits after writing the
/// commit marker ("close" or "restart"); a marker-less exit (crash, shutdown) installs nothing.
/// It swaps in the new aaa.exe, keeping the old one until the new one is in place, and reopens
/// aaa only for "restart" (or to put things back after a failed swap). It removes the whole
/// stage in every case, unless a failed swap left the only copy of the old aaa.exe there.
#[cfg(windows)]
const AAA_HELPER: &str = r#"$ErrorActionPreference = 'Stop'
$stage = $PSScriptRoot
$plan = Get-Content -LiteralPath (Join-Path $stage 'plan.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$installation = [string]$plan.installation
$exe = [string]$plan.exe
function Clear-Stage {
  $ErrorActionPreference = 'SilentlyContinue'
  Get-ChildItem -LiteralPath $stage -Force |
    Where-Object { $_.Name -notin @('owner', 'installed') } |
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
  $remaining = @(Get-ChildItem -LiteralPath $stage -Force |
    Where-Object { $_.Name -notin @('owner', 'installed') })
  if ($remaining.Count -eq 0) {
    Remove-Item -LiteralPath (Join-Path $stage 'installed') -Force -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath (Join-Path $stage 'installed')) { return }
    Remove-Item -LiteralPath (Join-Path $stage 'owner') -Force -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath (Join-Path $stage 'owner')) { return }
    Remove-Item -LiteralPath $stage -Force -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath $stage) {
      [IO.File]::WriteAllText((Join-Path $stage 'owner'), 'serein-updater-v1')
    }
  }
}
[IO.File]::WriteAllText((Join-Path $stage 'helper-ready'), [string]$PID)
while (!(Test-Path -LiteralPath $plan.marker)) {
  if (!(Get-Process -Id $plan.parent -ErrorAction SilentlyContinue)) {
    if (Test-Path -LiteralPath $plan.marker) { break }
    Clear-Stage
    exit
  }
  Start-Sleep -Seconds 1
}
$reopen = ([IO.File]::ReadAllText([string]$plan.marker)).Trim() -eq 'restart'
$process = Get-Process -Id $plan.parent -ErrorAction SilentlyContinue
if ($process -and !$process.WaitForExit(120000)) { exit }
$target = Join-Path $installation $exe
$source = Join-Path (Join-Path $stage 'package') $exe
$backup = Join-Path $stage 'previous'
[IO.Directory]::CreateDirectory($backup) | Out-Null
$saved = Join-Path $backup $exe
$moved = $false
try {
  for ($try = 0; $try -lt 20; $try++) {
    try { Move-Item -LiteralPath $target -Destination $saved; $moved = $true; break }
    catch { Start-Sleep -Milliseconds 500 }
  }
  if (!$moved) { throw 'aaa.exe is still in use' }
  Move-Item -LiteralPath $source -Destination $target
  if ($reopen) { Start-Process -FilePath $target -WorkingDirectory $installation }
} catch {
  if ($moved) {
    if (Test-Path -LiteralPath $target) { Remove-Item -LiteralPath $target -Force -ErrorAction SilentlyContinue }
    Move-Item -LiteralPath $saved -Destination $target -ErrorAction SilentlyContinue
  }
  if ($reopen) { Start-Process -FilePath $target -WorkingDirectory $installation -ErrorAction SilentlyContinue }
  if ((Test-Path -LiteralPath $target) -and !(Test-Path -LiteralPath $saved)) { Clear-Stage }
  exit 1
}
try {
  [IO.File]::WriteAllText((Join-Path $stage 'installed'), '')
} catch {
}
Clear-Stage
"#;

#[cfg(windows)]
const WINDOWS_HELPER: &str = r#"$ErrorActionPreference = 'Stop'
$stage = $PSScriptRoot
$plan = Get-Content -LiteralPath (Join-Path $stage 'plan.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$installation = [string]$plan.installation
[IO.File]::WriteAllText((Join-Path $stage 'helper-ready'), [string]$PID)
while (!(Test-Path -LiteralPath $plan.marker)) {
  if (!(Get-Process -Id $plan.parent -ErrorAction SilentlyContinue)) {
    if (Test-Path -LiteralPath $plan.marker) { break }
    exit
  }
  Start-Sleep -Milliseconds 250
}
$process = Get-Process -Id $plan.parent -ErrorAction SilentlyContinue
if ($process -and !$process.WaitForExit(120000)) { exit }
$backup = Join-Path $stage 'previous'
[IO.Directory]::CreateDirectory($backup) | Out-Null
$moved = [Collections.Generic.List[string]]::new()
$replaced = [Collections.Generic.List[string]]::new()
try {
  foreach ($name in $plan.files) {
    $source = Join-Path (Join-Path $stage 'package') $name
    if (!(Test-Path -LiteralPath $source)) { continue }
    $target = Join-Path $installation $name
    if (Test-Path -LiteralPath $target) {
      Move-Item -LiteralPath $target -Destination (Join-Path $backup $name)
      $moved.Add($name)
    }
    Move-Item -LiteralPath $source -Destination $target
    $replaced.Add($name)
  }
  $uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Serein'
  if ($plan.version -and (Test-Path -LiteralPath $uninstallKey)) {
    Set-ItemProperty -LiteralPath $uninstallKey -Name 'DisplayVersion' -Value ([string]$plan.version) -ErrorAction SilentlyContinue
  }
  Start-Process -FilePath (Join-Path $installation 'serein.exe') -WorkingDirectory $installation
} catch {
  foreach ($name in $replaced) {
    $target = Join-Path $installation $name
    if (Test-Path -LiteralPath $target) { Move-Item -LiteralPath $target -Destination (Join-Path (Join-Path $stage 'package') $name) -ErrorAction SilentlyContinue }
  }
  foreach ($name in $moved) {
    Move-Item -LiteralPath (Join-Path $backup $name) -Destination (Join-Path $installation $name) -ErrorAction SilentlyContinue
  }
  Start-Process -FilePath (Join-Path $installation 'serein.exe') -WorkingDirectory $installation -ErrorAction SilentlyContinue
  exit 1
}
try {
  [IO.File]::WriteAllText((Join-Path $stage 'installed'), '')
} catch {
}
Get-ChildItem -LiteralPath $stage -Force |
  Where-Object { $_.Name -notin @('owner', 'installed') } |
  Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
$remaining = @(Get-ChildItem -LiteralPath $stage -Force |
  Where-Object { $_.Name -notin @('owner', 'installed') })
if ($remaining.Count -eq 0) {
  Remove-Item -LiteralPath (Join-Path $stage 'installed') -Force -ErrorAction SilentlyContinue
  if (Test-Path -LiteralPath (Join-Path $stage 'installed')) { exit 0 }
  Remove-Item -LiteralPath (Join-Path $stage 'owner') -Force -ErrorAction SilentlyContinue
  if (Test-Path -LiteralPath (Join-Path $stage 'owner')) { exit 0 }
  Remove-Item -LiteralPath $stage -Force -ErrorAction SilentlyContinue
  if (Test-Path -LiteralPath $stage) {
    [IO.File]::WriteAllText((Join-Path $stage 'owner'), 'serein-updater-v1')
  }
}
"#;

#[cfg(any(test, feature = "demo"))]
pub(super) fn debug_check() -> Result<(), String> {
	let mut header = [0; 20];
	header[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
	header[8..11].copy_from_slice(b"AI\x02");
	header[16] = 2;
	header[18] = 62;
	if !appimage_header(&header) || appimage_header(&header[..19]) {
		return Err("AppImage header validation failed.".into());
	}
	header[18] = 183;
	if appimage_header(&header) {
		return Err("Wrong AppImage architecture accepted.".into());
	}

	for path in [
		"../escape",
		"/absolute",
		"C:/absolute",
		"a/../../b",
		"a\\b",
		"a/CON.txt",
		"a/file:stream",
		"a/file. ",
	] {
		if safe_path(path).is_ok() {
			return Err(format!("Archive path validation accepted {path}"));
		}
	}
	if safe_path("Serein.app/Contents/MacOS/serein").is_err() {
		return Err("Valid archive path rejected.".into());
	}
	// Serein Mods (aaa): a patch made like serein-mods/tools/aaa-delta's is small, rebuilds its
	// target exactly from the right base, and is refused for any other base.
	{
		use sha2::{Digest, Sha256};
		let failed = |_| "Patch encoding failed.".to_owned();
		let base: Vec<u8> = (0..300_000_u32)
			.flat_map(|i| i.wrapping_mul(2_654_435_761).to_le_bytes())
			.collect();
		let mut target = base.clone();
		target[1000..1100].fill(7);
		target.extend_from_slice(b"new code");
		let mut encoder =
			zstd::stream::Encoder::with_ref_prefix(Vec::new(), 19, &base).map_err(failed)?;
		encoder.long_distance_matching(true).map_err(failed)?;
		encoder.window_log(28).map_err(failed)?;
		encoder.include_checksum(true).map_err(failed)?;
		encoder
			.set_pledged_src_size(Some(target.len() as u64))
			.map_err(failed)?;
		encoder.write_all(&target).map_err(failed)?;
		let patch = encoder.finish().map_err(failed)?;
		let expected: [u8; 32] = Sha256::digest(&target).into();
		if rebuild(&base, &patch, &expected)? != target || patch.len() > target.len() / 10 {
			return Err("A patch did not rebuild its target compactly.".into());
		}
		let mut wrong = base.clone();
		wrong[5000] ^= 1;
		if rebuild(&wrong, &patch, &expected).is_ok()
			|| rebuild(&base, &patch, &[0; 32]).is_ok()
		{
			return Err("A patch was accepted for the wrong base or checksum.".into());
		}
	}
	let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
	writer
		.start_file(
			"Serein.app/Contents/MacOS/serein",
			zip::write::SimpleFileOptions::default(),
		)
		.map_err(|_| "Cannot create synthetic ZIP.")?;
	writer
		.write_all(b"synthetic")
		.map_err(|_| "Cannot create synthetic ZIP.")?;
	let mut archive = writer
		.finish()
		.map_err(|_| "Cannot finish synthetic ZIP.")?;
	let directory_start = preflight_zip(&mut archive)?;
	let reading_metadata = Arc::new(AtomicBool::new(true));
	let mut parsed = zip::ZipArchive::with_config(
		zip::read::Config {
			archive_offset: zip::read::ArchiveOffset::Known(0),
		},
		MetadataReader {
			file: archive.clone(),
			directory_start,
			reading_metadata: Arc::clone(&reading_metadata),
		},
	)
	.map_err(|_| "Guarded ZIP metadata failed.")?;
	reading_metadata.store(false, Ordering::Relaxed);
	let mut decoded = Vec::new();
	parsed
		.by_index(0)
		.map_err(|_| "Synthetic ZIP entry missing.")?
		.take(32)
		.read_to_end(&mut decoded)
		.map_err(|_| "Synthetic ZIP decoding failed.")?;
	if decoded != b"synthetic" {
		return Err("Guarded ZIP payload decoding failed.".into());
	}
	let mut bytes = archive.into_inner();
	let length = bytes.len();
	bytes[length - 12] = 0xff;
	bytes[length - 11] = 0xff;
	if preflight_zip(&mut std::io::Cursor::new(bytes)).is_ok() {
		return Err("Oversized ZIP directory accepted.".into());
	}

	#[cfg(windows)]
	{
		use std::os::windows::fs::OpenOptionsExt;

		let mut nonce = [0_u8; 8];
		getrandom::fill(&mut nonce).map_err(|_| "Cannot create cleanup check storage.")?;
		let directory = std::env::temp_dir().join(format!(
			"serein-update-cleanup-check-{:016x}",
			u64::from_ne_bytes(nonce)
		));
		fs::create_dir(&directory).map_err(|_| "Cannot create cleanup check storage.")?;
		fs::write(directory.join("owner"), b"serein-updater-v1")
			.map_err(|_| "Cannot create cleanup ownership marker.")?;
		let locked = fs::OpenOptions::new()
			.write(true)
			.create_new(true)
			.share_mode(0)
			.open(directory.join("locked"))
			.map_err(|_| "Cannot create locked cleanup fixture.")?;
		let installed = fs::OpenOptions::new()
			.write(true)
			.create_new(true)
			.share_mode(0)
			.open(directory.join("installed"))
			.map_err(|_| "Cannot create locked installed marker.")?;
		cleanup(&directory);
		if !directory.join("owner").is_file() || !directory.join("locked").is_file() {
			return Err("Partial cleanup discarded its ownership marker.".into());
		}
		drop(locked);
		cleanup(&directory);
		if !directory.join("owner").is_file() || !directory.join("installed").is_file() {
			return Err("Locked installed marker discarded stage ownership.".into());
		}
		drop(installed);
		cleanup(&directory);
		if directory.exists() {
			return Err("Unlocked update storage was not cleaned.".into());
		}
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	#[test]
	fn guarded_zip_reader_and_archive_limits() {
		super::debug_check().unwrap();
	}

	#[cfg(windows)]
	struct Folder(std::path::PathBuf);
	#[cfg(windows)]
	impl Folder {
		fn new(label: &str) -> Self {
			let mut nonce = [0_u8; 8];
			getrandom::fill(&mut nonce).unwrap();
			let path = std::env::temp_dir().join(format!(
				"pheme-update-{label}-{:016x}",
				u64::from_ne_bytes(nonce)
			));
			std::fs::create_dir(&path).unwrap();
			std::fs::write(path.join("pheme.exe"), b"old").unwrap();
			Self(path)
		}
		fn names(&self) -> Vec<String> {
			let mut names: Vec<_> = std::fs::read_dir(&self.0)
				.unwrap()
				.map(|entry| entry.unwrap().file_name().into_string().unwrap())
				.collect();
			names.sort();
			names
		}
		/// A verified update for `pheme.exe`, owned by the process `pid`.
		fn stage(&self, pid: u32) -> std::path::PathBuf {
			let stage = self.0.join(format!("{}{pid}", super::STAGE_PREFIX));
			std::fs::create_dir_all(stage.join("package")).unwrap();
			std::fs::write(stage.join("owner"), b"serein-updater-v1").unwrap();
			std::fs::write(stage.join("package/pheme.exe"), b"new").unwrap();
			let plan = serde_json::json!({
				"installation": self.0,
				"parent": pid,
				"exe": "pheme.exe",
				"marker": stage.join("commit"),
			});
			std::fs::write(stage.join("plan.json"), plan.to_string()).unwrap();
			stage
		}
	}
	#[cfg(windows)]
	impl Drop for Folder {
		fn drop(&mut self) {
			let _ = std::fs::remove_dir_all(&self.0);
		}
	}
	/// The ID of a process that has already exited.
	#[cfg(windows)]
	fn exited() -> u32 {
		let mut child = super::powershell()
			.args(["-NoProfile", "-Command", "exit"])
			.spawn()
			.unwrap();
		child.wait().unwrap();
		child.id()
	}

	/// Serein Mods: runs the real install helper. Whether the update installs, the app crashed
	/// before closing normally, or the swap fails, only the program is left in its folder.
	#[cfg(windows)]
	#[test]
	fn the_install_helper_leaves_only_the_program() {
		for (label, marker, package, expected) in [
			("installed", true, true, "new"),
			("crashed", false, true, "old"),
			("failed", true, false, "old"),
		] {
			let folder = Folder::new(label);
			let stage = folder.stage(exited());
			if marker {
				std::fs::write(stage.join("commit"), b"close").unwrap();
			}
			if !package {
				std::fs::remove_file(stage.join("package/pheme.exe")).unwrap();
			}
			let script = stage.join("install.ps1");
			std::fs::write(&script, super::AAA_HELPER).unwrap();
			super::powershell()
				.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
				.arg(&script)
				.current_dir(std::env::temp_dir())
				.status()
				.unwrap();
			assert_eq!(folder.names(), ["pheme.exe"], "{label}");
			let program = std::fs::read_to_string(folder.0.join("pheme.exe")).unwrap();
			assert_eq!(program, expected, "{label}");
		}
	}

	/// Serein Mods: the lock file goes with its lock, and leftovers of earlier updates are
	/// swept, except this process's own update and the only copy of a program.
	#[cfg(windows)]
	#[test]
	fn locks_and_leftovers_do_not_stay_behind() {
		let folder = Folder::new("sweep");
		let lock = super::StorageLock::acquire(&folder.0).unwrap();
		assert!(folder.0.join(super::LOCK_FILE).is_file());
		drop(lock);
		assert_eq!(folder.names(), ["pheme.exe"]);

		std::fs::write(folder.0.join(super::LOCK_FILE), b"").unwrap();
		let old = folder.stage(exited());
		std::fs::create_dir(old.join("previous")).unwrap();
		std::fs::write(old.join("previous/pheme.exe"), b"older").unwrap();
		let own = folder.stage(std::process::id());
		super::sweep(&folder.0);
		assert!(!old.exists() && own.is_dir());
		assert!(!folder.0.join(super::LOCK_FILE).exists());
		std::fs::remove_dir_all(own).unwrap();

		let only = folder.stage(exited());
		std::fs::create_dir(only.join("previous")).unwrap();
		std::fs::rename(folder.0.join("pheme.exe"), only.join("previous/pheme.exe")).unwrap();
		super::sweep(&folder.0);
		assert!(only.join("previous/pheme.exe").is_file(), "The only copy is kept");
	}
}
