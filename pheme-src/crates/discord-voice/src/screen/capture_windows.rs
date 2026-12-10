use super::{
	MAX_FRAME_HEIGHT, MAX_FRAME_WIDTH, MAX_SOURCE_BYTES, MAX_SOURCE_HEIGHT, MAX_SOURCE_WIDTH,
	MAX_SOURCES, bounded_name,
};
use crate::screen::convert::Picture;
use crate::screen::{AudioChunk, RawFrame, Settings as CaptureSettings, Source, SourceId};
use std::borrow::Cow;
use std::sync::{
	Arc,
	atomic::{AtomicBool, AtomicU64, Ordering},
	mpsc::SyncSender,
};
use std::time::{Duration, Instant};
use windows_capture::{
	capture::{CaptureControl, Context, GraphicsCaptureApiHandler},
	frame::Frame,
	graphics_capture_api::{GraphicsCaptureApi, InternalCaptureControl},
	monitor::Monitor,
	settings::{
		ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
		MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
	},
	window::Window,
};

#[path = "audio_windows.rs"]
mod audio;

fn monitor_id(monitor: &Monitor) -> u64 {
	u64::try_from(monitor.as_raw_hmonitor() as usize).unwrap_or(0)
}

fn window_id(window: &Window) -> u64 {
	u64::try_from(window.as_raw_hwnd() as usize).unwrap_or(0)
}

pub(crate) fn sources() -> Result<Vec<Source>, &'static str> {
	let mut sources = Vec::with_capacity(MAX_SOURCES);
	for monitor in Monitor::enumerate().map_err(|_| "Displays could not be enumerated")? {
		let (Ok(width), Ok(height)) = (monitor.width(), monitor.height()) else {
			continue;
		};
		if width == 0 || height == 0 || width > MAX_SOURCE_WIDTH || height > MAX_SOURCE_HEIGHT {
			continue;
		}
		let name = monitor
			.name()
			.or_else(|_| monitor.device_string())
			.unwrap_or_else(|_| "Display".to_owned());
		sources.push(Source {
			id: SourceId::Display(monitor_id(&monitor)),
			name: bounded_name(name),
			width,
			height,
			refresh_hz: monitor.refresh_rate().unwrap_or(0),
		});
		if sources.len() == MAX_SOURCES {
			return Ok(sources);
		}
	}

	for window in Window::enumerate().map_err(|_| "Windows could not be enumerated")? {
		let Ok(title) = window.title() else {
			continue;
		};
		let (Ok(width), Ok(height)) = (window.width(), window.height()) else {
			continue;
		};
		let (Ok(width), Ok(height)) = (u32::try_from(width), u32::try_from(height)) else {
			continue;
		};
		if title.trim().is_empty()
			|| width == 0
			|| height == 0
			|| width > MAX_SOURCE_WIDTH
			|| height > MAX_SOURCE_HEIGHT
		{
			continue;
		}
		sources.push(Source {
			id: SourceId::Window(window_id(&window)),
			name: bounded_name(title),
			width,
			height,
			refresh_hz: window
				.monitor()
				.and_then(|monitor| monitor.refresh_rate().ok())
				.unwrap_or(0),
		});
		if sources.len() == MAX_SOURCES {
			break;
		}
	}
	Ok(sources)
}

#[derive(Clone)]
struct Flags {
	frames: SyncSender<RawFrame>,
	stop: Arc<AtomicBool>,
	pending: Arc<AtomicBool>,
	next_frame: Instant,
	interval: Duration,
	/// The selected quality: a source over the sharing budget is fitted into it.
	quality: tokio::sync::watch::Receiver<CaptureSettings>,
	/// When the fullscreen game capture last delivered a picture; this capture pauses meanwhile.
	duplicated: Arc<AtomicU64>,
	epoch: Instant,
}

struct Handler(Flags, Readback);

/// How long a picture from the fullscreen game capture keeps the ordinary capture paused.
const DUPLICATED_RECENTLY: u64 = 300;

fn millis_since(epoch: Instant) -> u64 {
	u64::try_from(epoch.elapsed().as_millis()).unwrap_or(u64::MAX).max(1)
}

/// Copies a mapped picture out, fitted into the selected quality when it is over the sharing
/// budget. Returns the picture's size and packed BGRA rows.
fn copy_out(
	settings: CaptureSettings,
	width: u32,
	height: u32,
	source: &[u8],
	stride: usize,
) -> Result<(u32, u32, Vec<u8>), &'static str> {
	let row_bytes = (width as usize)
		.checked_mul(4)
		.ok_or("Captured frame dimensions are invalid")?;
	if source.len() > MAX_SOURCE_BYTES || stride < row_bytes {
		return Err("Captured frame stride exceeds the capture limit");
	}
	let (picture_width, picture_height) = shared_picture(settings, width, height);
	let data = if (picture_width, picture_height) == (width, height) {
		let data_len = row_bytes
			.checked_mul(height as usize)
			.ok_or("Captured frame dimensions are invalid")?;
		let mut data = Vec::with_capacity(data_len);
		for row in source.chunks_exact(stride).take(height as usize) {
			data.extend_from_slice(&row[..row_bytes]);
		}
		if data.len() != data_len {
			return Err("Captured frame buffer is incomplete");
		}
		data
	} else {
		Picture {
			data: source,
			width,
			height,
			stride,
		}
		.scaled(picture_width, picture_height)?
	};
	Ok((picture_width, picture_height, data))
}

/// Serein Mods: copies captured pictures out of the graphics card.
///
/// One staging texture is reused instead of a new one per picture, and the wait for the copy is
/// bounded. Capture work runs at high GPU priority: a game rendering at an uncapped frame rate
/// (typical in exclusive fullscreen) keeps the card fully busy, and the copy would otherwise wait
/// behind the game's frames, freezing or stuttering the share.
#[allow(unsafe_code)]
mod readback {
	use std::time::{Duration, Instant};
	use windows::Win32::Graphics::{
		Direct3D11::{
			D3D11_CPU_ACCESS_READ, D3D11_MAP_FLAG_DO_NOT_WAIT, D3D11_MAP_READ,
			D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING, ID3D11Device,
			ID3D11DeviceContext, ID3D11Texture2D,
		},
		Dxgi::{Common::DXGI_SAMPLE_DESC, DXGI_ERROR_WAS_STILL_DRAWING, IDXGIDevice},
	};
	use capture_windows_core::Interface as Capture;
	use windows::core::Interface;

	/// Highest priority `IDXGIDevice::SetGPUThreadPriority` accepts.
	const GPU_PRIORITY: i32 = 7;

	#[derive(Default)]
	pub(super) struct Readback {
		staging: Option<(ID3D11Texture2D, u32, u32)>,
		prioritized: bool,
	}
	// SAFETY: the capture library serializes frame callbacks behind one lock, so the texture is
	// only used by one thread at a time, always with the device that created it.
	unsafe impl Send for Readback {}

	/// Borrows a COM pointer from the capture library's `windows` version as this crate's.
	fn borrow<T: Interface>(raw: *mut core::ffi::c_void) -> Option<T> {
		// SAFETY: `raw` is a live COM pointer of interface `T` owned by the current frame;
		// `from_raw_borrowed` takes no reference and `cloned` adds one.
		unsafe { T::from_raw_borrowed(&raw) }.cloned()
	}

	pub(super) enum Read {
		Rows { data: Vec<u8> },
		/// The copy did not finish in time; the next picture replaces it.
		Late,
	}

	impl Readback {
		pub(super) fn read(
			&mut self,
			frame: &windows_capture::frame::Frame<'_>,
			row_bytes: usize,
			budget: Duration,
			mut consume: impl FnMut(&[u8], usize) -> Result<Vec<u8>, &'static str>,
		) -> Result<Read, &'static str> {
			const UNREADABLE: &str = "Captured frame could not be read";
			let device: ID3D11Device =
				borrow(Capture::as_raw(frame.device())).ok_or(UNREADABLE)?;
			let context: ID3D11DeviceContext =
				borrow(Capture::as_raw(frame.device_context())).ok_or(UNREADABLE)?;
			let texture: ID3D11Texture2D =
				borrow(Capture::as_raw(frame.as_raw_texture())).ok_or(UNREADABLE)?;
			if !self.prioritized {
				self.prioritized = true;
				if let Ok(dxgi) = device.cast::<IDXGIDevice>() {
					// SAFETY: a plain setter on a live device; failure keeps normal priority.
					let _ = unsafe { dxgi.SetGPUThreadPriority(GPU_PRIORITY) };
				}
			}
			let (width, height) = (frame.width(), frame.height());
			let mut source = D3D11_TEXTURE2D_DESC::default();
			// SAFETY: fills a plain struct from a live texture.
			unsafe { texture.GetDesc(&mut source) };
			if self
				.staging
				.as_ref()
				.is_none_or(|(_, w, h)| (*w, *h) != (width, height))
			{
				let desc = D3D11_TEXTURE2D_DESC {
					Width: width,
					Height: height,
					MipLevels: 1,
					ArraySize: 1,
					Format: source.Format,
					SampleDesc: DXGI_SAMPLE_DESC {
						Count: 1,
						Quality: 0,
					},
					Usage: D3D11_USAGE_STAGING,
					BindFlags: 0,
					CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
					MiscFlags: 0,
				};
				let mut staging = None;
				// SAFETY: a valid description and an out-pointer that lives for the call.
				unsafe { device.CreateTexture2D(&desc, None, Some(&mut staging)) }
					.map_err(|_| UNREADABLE)?;
				self.staging = Some((staging.ok_or(UNREADABLE)?, width, height));
			}
			let staging = &self.staging.as_ref().expect("staging texture").0;
			// SAFETY: both textures belong to this device and have the same size and format.
			unsafe {
				context.CopyResource(staging, &texture);
				context.Flush();
			}
			let deadline = Instant::now() + budget;
			let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
			loop {
				// SAFETY: maps the staging texture for reading; it is unmapped below.
				match unsafe {
					context.Map(
						staging,
						0,
						D3D11_MAP_READ,
						D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32,
						Some(&mut mapped),
					)
				} {
					Ok(()) => break,
					Err(error) if error.code() == DXGI_ERROR_WAS_STILL_DRAWING => {
						if Instant::now() >= deadline {
							return Ok(Read::Late);
						}
						std::thread::sleep(Duration::from_micros(500));
					}
					Err(_) => return Err(UNREADABLE),
				}
			}
			let stride = mapped.RowPitch as usize;
			let result = stride
				.checked_mul(height as usize)
				.filter(|_| stride >= row_bytes && !mapped.pData.is_null())
				.ok_or("Captured frame stride is invalid")
				.and_then(|len| {
					// SAFETY: the mapped subresource spans `RowPitch * height` bytes until Unmap.
					let rows = unsafe { std::slice::from_raw_parts(mapped.pData.cast::<u8>(), len) };
					consume(rows, stride)
				});
			// SAFETY: unmaps the subresource mapped above.
			unsafe { context.Unmap(staging, 0) };
			result.map(|data| Read::Rows { data })
		}
	}

	/// Raises this process's GPU scheduling class while a share runs, so the desktop
	/// compositor's capture work is not starved by a full-screen game either.
	pub(super) struct ProcessPriority;
	/// Captures alive now; a source change briefly runs two.
	static RAISED: std::sync::Mutex<usize> = std::sync::Mutex::new(0);
	impl ProcessPriority {
		pub(super) fn raise() -> Self {
			let mut raised = RAISED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
			if *raised == 0 {
				set(windows::Wdk::Graphics::Direct3D::D3DKMT_SCHEDULINGPRIORITYCLASS_HIGH);
			}
			*raised += 1;
			Self
		}
	}
	impl Drop for ProcessPriority {
		fn drop(&mut self) {
			let mut raised = RAISED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
			*raised = raised.saturating_sub(1);
			if *raised == 0 {
				set(windows::Wdk::Graphics::Direct3D::D3DKMT_SCHEDULINGPRIORITYCLASS_NORMAL);
			}
		}
	}
	fn set(class: windows::Wdk::Graphics::Direct3D::D3DKMT_SCHEDULINGPRIORITYCLASS) {
		// SAFETY: the pseudo handle of this process; failure leaves the class unchanged.
		let _ = unsafe {
			windows::Wdk::Graphics::Direct3D::D3DKMTSetProcessSchedulingPriorityClass(
				windows::Win32::System::Threading::GetCurrentProcess(),
				class,
			)
		};
	}
}
use readback::{ProcessPriority, Read, Readback};

/// Serein Mods: the fullscreen game capture for whole-screen shares.
///
/// Some fullscreen games hand their frames to the display without the desktop compositor, so
/// the ordinary capture sees few of them and the share stutters. Windows Desktop Duplication
/// reads the display itself. It runs while a fullscreen program is in front of the shared screen,
/// or always when the owner turns it on, and pauses the ordinary capture only while it delivers
/// pictures; if it cannot start, the ordinary capture carries on.
#[allow(unsafe_code)]
mod duplication {
	use super::{
		CaptureSettings, DUPLICATED_RECENTLY, Monitor, RawFrame, copy_out, millis_since,
		shared_picture,
	};
	use capture_windows::Win32::Graphics::Dxgi::{
		DXGI_OUTDUPL_FRAME_INFO, DXGI_OUTDUPL_POINTER_SHAPE_INFO,
		DXGI_OUTDUPL_POINTER_SHAPE_TYPE_COLOR, DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MASKED_COLOR,
		DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MONOCHROME, IDXGIOutputDuplication,
	};
	use std::sync::{
		Arc,
		atomic::{AtomicBool, AtomicU64, Ordering},
		mpsc::SyncSender,
	};
	use std::time::{Duration, Instant};
	use windows::Win32::{
		Foundation::RECT,
		Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromWindow},
		UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowRect},
	};
	use windows_capture::{
		d3d11::StagingTexture,
		dxgi_duplication_api::{DxgiDuplicationApi, DxgiDuplicationFormat, Error},
	};

	/// How often the window in front is checked.
	const CHECK: Duration = Duration::from_millis(500);
	/// A pointer shape larger than this is ignored (Windows' largest is 256x256 32-bit).
	const MAX_SHAPE_BYTES: u32 = 256 * 256 * 4;

	/// The ordinary capture's outputs and flags, shared with the fallback.
	pub(in super::super) struct Shared {
		pub(in super::super) frames: SyncSender<RawFrame>,
		pub(in super::super) stop: Arc<AtomicBool>,
		pub(in super::super) pending: Arc<AtomicBool>,
		pub(in super::super) quality: tokio::sync::watch::Receiver<CaptureSettings>,
		pub(in super::super) duplicated: Arc<AtomicU64>,
		pub(in super::super) epoch: Instant,
	}

	pub(in super::super) struct Fallback {
		end: Arc<AtomicBool>,
		thread: Option<std::thread::JoinHandle<()>>,
	}

	impl Fallback {
		pub(in super::super) fn start(monitor: Monitor, id: u64, shared: Shared) -> Self {
			let end = Arc::new(AtomicBool::new(false));
			let ending = end.clone();
			let thread = std::thread::Builder::new()
				.name("pheme-game-capture".into())
				.spawn(move || run(monitor, id, &shared, &ending))
				.ok();
			Self { end, thread }
		}
	}

	impl Drop for Fallback {
		fn drop(&mut self) {
			self.end.store(true, Ordering::Release);
			if let Some(thread) = self.thread.take() {
				let _ = thread.join();
			}
		}
	}

	fn wanted(id: u64) -> bool {
		client_core::screen::FULLSCREEN_GAME_CAPTURE.load(Ordering::Relaxed)
			|| fullscreen_in_front(id)
	}

	/// Whether the window in front fills the whole shared display, taskbar included.
	fn fullscreen_in_front(id: u64) -> bool {
		// SAFETY: read-only queries about the foreground window, with buffers and structs that
		// live for each call.
		unsafe {
			let window = GetForegroundWindow();
			if window.is_invalid() {
				return false;
			}
			let mut class = [0_u16; 64];
			let length = usize::try_from(GetClassNameW(window, &mut class)).unwrap_or(0);
			let class = String::from_utf16_lossy(&class[..length.min(class.len())]);
			// The desktop and the taskbar also fill a display.
			if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
				return false;
			}
			let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONULL);
			if monitor.is_invalid() || monitor.0 as usize as u64 != id {
				return false;
			}
			let mut info = MONITORINFO {
				cbSize: size_of::<MONITORINFO>() as u32,
				..Default::default()
			};
			let mut rect = RECT::default();
			if !GetMonitorInfoW(monitor, &mut info).as_bool()
				|| GetWindowRect(window, &mut rect).is_err()
			{
				return false;
			}
			let screen = info.rcMonitor;
			rect.left <= screen.left
				&& rect.top <= screen.top
				&& rect.right >= screen.right
				&& rect.bottom >= screen.bottom
		}
	}

	fn run(monitor: Monitor, id: u64, shared: &Shared, end: &AtomicBool) {
		let mut quality = shared.quality.clone();
		let mut duplication: Option<DxgiDuplicationApi> = None;
		let mut staging: Option<StagingTexture> = None;
		let mut pointer = Pointer::default();
		let mut active = false;
		let mut checked = Instant::now() - CHECK;
		let mut interval = Duration::ZERO;
		let mut next_frame = Instant::now();
		while !end.load(Ordering::Acquire) && !shared.stop.load(Ordering::Acquire) {
			if checked.elapsed() >= CHECK {
				checked = Instant::now();
				active = wanted(id);
			}
			if !active {
				// Stop duplicating at once, so the display can skip the compositor again.
				duplication = None;
				staging = None;
				std::thread::sleep(Duration::from_millis(100));
				continue;
			}
			if duplication.is_none() {
				match DxgiDuplicationApi::new_options(monitor, &[DxgiDuplicationFormat::Bgra8]) {
					Ok(started) => {
						// SAFETY: a plain setter on a live device; failure keeps normal priority.
						let _ = unsafe { started.dxgi_device().SetGPUThreadPriority(7) };
						duplication = Some(started);
						pointer = Pointer::default();
					}
					Err(_) => {
						// Another program in true exclusive fullscreen may refuse it for now.
						std::thread::sleep(Duration::from_millis(500));
						continue;
					}
				}
			}
			let Some(source) = duplication.as_mut() else {
				continue;
			};
			let mut frame = match source.acquire_next_frame(100) {
				Ok(frame) => frame,
				Err(Error::Timeout) => continue,
				Err(_) => {
					// Lost on a display mode change or fullscreen switch; start again.
					duplication = None;
					staging = None;
					std::thread::sleep(Duration::from_millis(50));
					continue;
				}
			};
			pointer.update(frame.frame_info(), frame.duplication());
			let now = Instant::now();
			let settings = *quality.borrow_and_update();
			let wanted_interval = Duration::from_secs_f64(1.0 / f64::from(settings.fps.max(1)));
			if wanted_interval != interval {
				interval = wanted_interval;
				next_frame = now;
			}
			if now + Duration::from_millis(2) < next_frame
				|| shared.pending.swap(true, Ordering::AcqRel)
			{
				continue;
			}
			next_frame = (next_frame + interval).max(now + interval / 2);
			let (width, height) = (frame.width(), frame.height());
			let format = frame.texture_desc().Format;
			if staging.as_ref().is_none_or(|texture| {
				let desc = texture.desc();
				(desc.Width, desc.Height, desc.Format) != (width, height, format)
			}) {
				staging = StagingTexture::new(frame.device(), width, height, format).ok();
			}
			let Some(texture) = staging.as_mut() else {
				shared.pending.store(false, Ordering::Release);
				continue;
			};
			let picture = frame.buffer_with(texture).ok().and_then(|mut buffer| {
				let stride = buffer.row_pitch() as usize;
				copy_out(settings, width, height, buffer.as_raw_buffer(), stride).ok()
			});
			let Some((picture_width, picture_height, mut data)) = picture else {
				shared.pending.store(false, Ordering::Release);
				continue;
			};
			// Duplication leaves the pointer out; draw it where the picture keeps its size.
			if settings.cursor && shared_picture(settings, width, height) == (width, height) {
				pointer.draw(&mut data, width, height);
			}
			if shared
				.frames
				.try_send(RawFrame {
					width: picture_width,
					height: picture_height,
					stride: picture_width as usize * 4,
					data,
				})
				.is_ok()
			{
				shared
					.duplicated
					.store(millis_since(shared.epoch), Ordering::Release);
			} else {
				shared.pending.store(false, Ordering::Release);
			}
		}
		// Hand the share back to the ordinary capture at once.
		shared.duplicated.store(0, Ordering::Release);
		let _ = DUPLICATED_RECENTLY;
	}

	/// The mouse pointer as Desktop Duplication reports it: position and shape arrive apart.
	#[derive(Default)]
	struct Pointer {
		visible: bool,
		x: i32,
		y: i32,
		shape: Vec<u8>,
		info: Option<DXGI_OUTDUPL_POINTER_SHAPE_INFO>,
	}

	impl Pointer {
		fn update(&mut self, frame: &DXGI_OUTDUPL_FRAME_INFO, duplication: &IDXGIOutputDuplication) {
			if frame.LastMouseUpdateTime != 0 {
				self.visible = frame.PointerPosition.Visible.as_bool();
				self.x = frame.PointerPosition.Position.x;
				self.y = frame.PointerPosition.Position.y;
			}
			let size = frame.PointerShapeBufferSize;
			if size == 0 || size > MAX_SHAPE_BYTES {
				return;
			}
			self.shape.resize(size as usize, 0);
			let mut required = 0;
			let mut info = DXGI_OUTDUPL_POINTER_SHAPE_INFO::default();
			// SAFETY: the buffer holds `size` bytes for the duration of the call.
			let read = unsafe {
				duplication.GetFramePointerShape(
					size,
					self.shape.as_mut_ptr().cast(),
					&mut required,
					&mut info,
				)
			};
			self.info = read.is_ok().then_some(info);
		}

		/// Draws the pointer onto packed BGRA rows of `width` by `height`.
		fn draw(&self, data: &mut [u8], width: u32, height: u32) {
			let Some(info) = self.info.filter(|_| self.visible) else {
				return;
			};
			let pitch = info.Pitch as usize;
			let kind = info.Type as i32;
			let monochrome = kind == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MONOCHROME.0;
			// A monochrome shape stacks its AND mask above its XOR mask.
			let rows = if monochrome { info.Height / 2 } else { info.Height };
			for row in 0..rows as usize {
				let y = self.y + row as i32;
				if y < 0 || y >= height as i32 {
					continue;
				}
				for column in 0..info.Width as usize {
					let x = self.x + column as i32;
					if x < 0 || x >= width as i32 {
						continue;
					}
					let at = (y as usize * width as usize + x as usize) * 4;
					let Some(pixel) = data.get_mut(at..at + 3) else {
						continue;
					};
					if monochrome {
						let bit = |row: usize| {
							self.shape
								.get(row * pitch + column / 8)
								.is_some_and(|byte| byte & (0x80 >> (column % 8)) != 0)
						};
						let (and, xor) = (bit(row), bit(row + rows as usize));
						for value in pixel.iter_mut() {
							if !and {
								*value = 0;
							}
							if xor {
								*value ^= 0xFF;
							}
						}
						continue;
					}
					let Some(source) = self.shape.get(row * pitch + column * 4..row * pitch + column * 4 + 4)
					else {
						continue;
					};
					if kind == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_COLOR.0 {
						let alpha = u16::from(source[3]);
						for (value, color) in pixel.iter_mut().zip(source) {
							*value = ((u16::from(*color) * alpha
								+ u16::from(*value) * (255 - alpha)
								+ 127) / 255) as u8;
						}
					} else if kind == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MASKED_COLOR.0 {
						if source[3] == 0 {
							pixel.copy_from_slice(&source[..3]);
						} else {
							for (value, color) in pixel.iter_mut().zip(source) {
								*value ^= color;
							}
						}
					}
				}
			}
		}
	}

	#[cfg(test)]
	mod tests {
		use super::*;

		#[test]
		fn the_pointer_is_drawn_inside_the_picture_only() {
			let mut pointer = Pointer {
				visible: true,
				x: -1,
				y: 1,
				shape: vec![0, 0, 255, 255, 0, 0, 255, 255],
				info: Some(DXGI_OUTDUPL_POINTER_SHAPE_INFO {
					Type: DXGI_OUTDUPL_POINTER_SHAPE_TYPE_COLOR.0 as u32,
					Width: 2,
					Height: 1,
					Pitch: 8,
					..Default::default()
				}),
			};
			let mut data = vec![0_u8; 2 * 2 * 4];
			pointer.draw(&mut data, 2, 2);
			// Only the shape's second column lands on the picture: row 1, column 0, opaque red.
			assert_eq!(&data[8..12], &[0, 0, 255, 0]);
			assert!(data[..8].iter().chain(&data[12..]).all(|byte| *byte == 0));
			pointer.visible = false;
			let mut hidden = vec![0_u8; 16];
			pointer.draw(&mut hidden, 2, 2);
			assert!(hidden.iter().all(|byte| *byte == 0));
		}
	}
}

impl GraphicsCaptureApiHandler for Handler {
	type Flags = Flags;
	type Error = &'static str;

	fn new(context: Context<Self::Flags>) -> Result<Self, Self::Error> {
		Ok(Self(context.flags, Readback::default()))
	}

	fn on_frame_arrived(
		&mut self,
		frame: &mut Frame,
		control: InternalCaptureControl,
	) -> Result<(), Self::Error> {
		if self.0.stop.load(Ordering::Acquire) {
			control.stop();
			return Ok(());
		}
		let duplicated = self.0.duplicated.load(Ordering::Acquire);
		if duplicated != 0
			&& millis_since(self.0.epoch).saturating_sub(duplicated) < DUPLICATED_RECENTLY
		{
			return Ok(());
		}
		let now = Instant::now();
		let settings = *self.0.quality.borrow_and_update();
		let interval = Duration::from_secs_f64(1.0 / f64::from(settings.fps));
		if interval != self.0.interval {
			self.0.interval = interval;
			self.0.next_frame = now;
		}
		if now + Duration::from_millis(2) < self.0.next_frame
			|| self.0.pending.swap(true, Ordering::AcqRel)
		{
			return Ok(());
		}
		self.0.next_frame = (self.0.next_frame + self.0.interval).max(now + self.0.interval / 2);
		let (width, height) = (frame.width(), frame.height());
		if width == 0 || height == 0 || width > MAX_SOURCE_WIDTH || height > MAX_SOURCE_HEIGHT {
			self.0.stop.store(true, Ordering::Release);
			control.stop();
			return Err("Captured picture exceeds the capture limit");
		}
		let Some(row_bytes) = (width as usize).checked_mul(4) else {
			self.0.stop.store(true, Ordering::Release);
			control.stop();
			return Err("Captured frame dimensions are invalid");
		};
		// A picture over the sharing budget — a display above 4K, a window spanning two
		// displays, or a 4K window whose border and title bar push its rectangle past the
		// budget — is fitted into the selected quality as it is copied out, so the queue, the
		// local preview and the encoder keep that bound instead of the share failing.
		let (picture_width, picture_height) = shared_picture(settings, width, height);
		let copy = |source: &[u8], stride: usize| {
			copy_out(settings, width, height, source, stride).map(|(_, _, data)| data)
		};
		// A copy that misses one picture's time is dropped; the next picture replaces it.
		let budget = self.0.interval.clamp(Duration::from_millis(8), Duration::from_millis(50));
		let data = match self.1.read(frame, row_bytes, budget, copy) {
			Ok(Read::Rows { data }) => data,
			Ok(Read::Late) => {
				self.0.pending.store(false, Ordering::Release);
				return Ok(());
			}
			Err(reason) => {
				self.0.stop.store(true, Ordering::Release);
				control.stop();
				return Err(reason);
			}
		};
		if self
			.0
			.frames
			.try_send(RawFrame {
				width: picture_width,
				height: picture_height,
				stride: picture_width as usize * 4,
				data,
			})
			.is_err()
		{
			self.0.pending.store(false, Ordering::Release);
		}
		Ok(())
	}

	fn on_closed(&mut self) -> Result<(), Self::Error> {
		self.0.stop.store(true, Ordering::Release);
		Ok(())
	}
}

pub(crate) struct Capture {
	/// Stopped first, so the ordinary capture is never left paused for it.
	fallback: Option<duplication::Fallback>,
	control: Option<CaptureControl<Handler, &'static str>>,
	audio: Option<audio::Audio>,
	_priority: ProcessPriority,
}

impl Capture {
	/// Starts capturing the selected source and, when asked, system audio. A failure carries the
	/// reason shown to the person, including the Windows error code when audio reported one.
	#[allow(clippy::too_many_arguments)] // One capture's output, stop, readiness, audio and consent flags.
	pub(crate) fn start(
		settings: CaptureSettings,
		quality: tokio::sync::watch::Receiver<CaptureSettings>,
		frames: SyncSender<RawFrame>,
		audio: Option<tokio::sync::mpsc::Sender<AudioChunk>>,
		stop: Arc<AtomicBool>,
		ready: Arc<AtomicBool>,
		audio_active: Arc<AtomicBool>,
		audio_epoch: Arc<AtomicU64>,
		pending: Arc<AtomicBool>,
		// The worker's cancellation: a stopped share gives up a pending consent wait.
		cancel: Arc<AtomicBool>,
	) -> Result<Self, Cow<'static, str>> {
		if settings.width == 0
			|| settings.height == 0
			|| settings.width > MAX_FRAME_WIDTH
			|| settings.height > MAX_FRAME_HEIGHT
			|| settings.fps == 0
		{
			return Err("Invalid screen capture settings".into());
		}
		// The shared window's process, so a window share captures only that application's audio.
		let mut window_process = None;
		let mut capture = match settings.source {
			SourceId::Display(id) => {
				let monitor = Monitor::enumerate()
					.map_err(|_| "Displays could not be enumerated")?
					.into_iter()
					.find(|monitor| monitor_id(monitor) == id)
					.ok_or("Selected display is no longer available")?;
				let duplicated = Arc::new(AtomicU64::new(0));
				let epoch = Instant::now();
				let fallback = duplication::Fallback::start(
					monitor,
					id,
					duplication::Shared {
						frames: frames.clone(),
						stop: stop.clone(),
						pending: pending.clone(),
						quality: quality.clone(),
						duplicated: duplicated.clone(),
						epoch,
					},
				);
				start_item(
					settings,
					quality,
					monitor,
					frames,
					stop.clone(),
					pending,
					cancel,
					duplicated,
					epoch,
				)
				.map(|mut capture| {
					capture.fallback = Some(fallback);
					capture
				})
			}
			SourceId::Window(id) => {
				let window = Window::enumerate()
					.map_err(|_| "Windows could not be enumerated")?
					.into_iter()
					.find(|window| window_id(window) == id)
					.ok_or("Selected window is no longer available")?;
				if audio.is_some() {
					window_process = Some(
						window
							.process_id()
							.map_err(|_| "Could not identify the window's audio source")?,
					);
				}
				start_item(
					settings,
					quality,
					window,
					frames,
					stop.clone(),
					pending,
					cancel,
					Arc::new(AtomicU64::new(0)),
					Instant::now(),
				)
			}
			#[allow(unreachable_patterns)] // Portal may be absent from platform-scoped models.
			_ => return Err("The desktop screen picker is available only on Linux".into()),
		}?;
		if let Some(send) = audio {
			capture.audio = Some(audio::Audio::start(
				send,
				stop,
				ready,
				audio_active,
				audio_epoch,
				window_process,
			)?);
		}
		Ok(capture)
	}

	/// Whether system audio capture has failed or its worker has ended.
	pub(crate) fn failed(&self) -> bool {
		self.audio.as_ref().is_some_and(audio::Audio::failed)
	}

	/// The status text for a stopped audio capture, with the Windows error code when known.
	pub(crate) fn failure(&self) -> Cow<'static, str> {
		self.audio.as_ref().map_or(
			Cow::Borrowed(
				"System audio capture stopped; check your output device or share without audio",
			),
			audio::Audio::failure,
		)
	}
}

/// A Windows capture with its own frame mailbox and audio admission flag.
pub(in crate::screen) struct Session {
	native: Capture,
	frames: std::sync::mpsc::Receiver<RawFrame>,
	stop: Arc<AtomicBool>,
	pending: Arc<AtomicBool>,
	audio_active: Arc<AtomicBool>,
	quality: tokio::sync::watch::Sender<CaptureSettings>,
}

impl Session {
	pub(in crate::screen) fn start(
		settings: CaptureSettings,
		audio: Option<tokio::sync::mpsc::Sender<AudioChunk>>,
		ready: Arc<AtomicBool>,
		audio_epoch: Arc<AtomicU64>,
		cancel: Arc<AtomicBool>,
		active: bool,
	) -> Result<Self, Cow<'static, str>> {
		let (send, frames) = std::sync::mpsc::sync_channel(1);
		let stop = Arc::new(AtomicBool::new(false));
		let pending = Arc::new(AtomicBool::new(false));
		let audio_active = Arc::new(AtomicBool::new(active));
		let (quality, capture_quality) = tokio::sync::watch::channel(settings);
		let native = Capture::start(
			settings,
			capture_quality,
			send,
			audio,
			stop.clone(),
			ready,
			audio_active.clone(),
			audio_epoch,
			pending.clone(),
			cancel,
		)?;
		Ok(Self {
			native,
			frames,
			stop,
			pending,
			audio_active,
			quality,
		})
	}

	pub(in crate::screen) fn failure(&self) -> Option<Cow<'static, str>> {
		if self.native.failed() {
			Some(self.native.failure())
		} else if self.stop.load(Ordering::Acquire) {
			Some("The selected screen or window stopped sharing".into())
		} else {
			None
		}
	}

	pub(in crate::screen) fn frame(
		&self,
		timeout: Duration,
	) -> Result<RawFrame, std::sync::mpsc::RecvTimeoutError> {
		let frame = self.frames.recv_timeout(timeout)?;
		self.pending.store(false, Ordering::Release);
		Ok(frame)
	}

	pub(in crate::screen) fn set_quality(&self, settings: CaptureSettings) {
		self.quality.send_replace(settings);
	}

	pub(in crate::screen) fn start_audio(&self) {
		self.audio_active.store(true, Ordering::Release);
	}
}

impl Drop for Session {
	fn drop(&mut self) {
		self.stop.store(true, Ordering::Release);
	}
}

trait NativeSource:
	TryInto<windows_capture::settings::GraphicsCaptureItemType> + Send + Copy + 'static
{
	fn dimensions(&self) -> Option<(u32, u32)>;
	/// Converts the source once, so Windows can answer with its permission decision.
	fn probe(&self) -> Result<(), &'static str>;
}

impl NativeSource for Monitor {
	fn dimensions(&self) -> Option<(u32, u32)> {
		self.width().ok().zip(self.height().ok())
	}
	fn probe(&self) -> Result<(), &'static str> {
		<Monitor as TryInto<windows_capture::settings::GraphicsCaptureItemType>>::try_into(*self)
			.map(|_| ())
			.map_err(|error| capture_refusal(error.code().0 as u32))
	}
}

impl NativeSource for Window {
	fn dimensions(&self) -> Option<(u32, u32)> {
		self.width()
			.ok()
			.and_then(|width| u32::try_from(width).ok())
			.zip(
				self.height()
					.ok()
					.and_then(|height| u32::try_from(height).ok()),
			)
	}
	fn probe(&self) -> Result<(), &'static str> {
		<Window as TryInto<windows_capture::settings::GraphicsCaptureItemType>>::try_into(*self)
			.map(|_| ())
			.map_err(|error| capture_refusal(error.code().0 as u32))
	}
}

/// The picture handed downstream: the captured size, or the selected quality that an
/// over-budget source is fitted into with its aspect ratio kept.
fn shared_picture(settings: CaptureSettings, width: u32, height: u32) -> (u32, u32) {
	if width <= MAX_FRAME_WIDTH && height <= MAX_FRAME_HEIGHT {
		return (width, height);
	}
	let fitted = settings.fitted_to(width, height);
	(fitted.width, fitted.height)
}

#[allow(clippy::too_many_arguments)] // One capture's stop, readiness, audio and cancellation flags.
fn start_item<T>(
	settings: CaptureSettings,
	quality: tokio::sync::watch::Receiver<CaptureSettings>,
	item: T,
	frames: SyncSender<RawFrame>,
	stop: Arc<AtomicBool>,
	pending: Arc<AtomicBool>,
	cancel: Arc<AtomicBool>,
	duplicated: Arc<AtomicU64>,
	epoch: Instant,
) -> Result<Capture, &'static str>
where
	T: NativeSource,
{
	let Some((width, height)) = item.dimensions() else {
		return Err("Selected source dimensions are unavailable");
	};
	// A window rectangle includes its border and title bar, so a 4K window measures more than
	// 4K. Only the source bound applies here; the captured picture is fitted into the selected
	// quality when it arrives.
	if width == 0 || height == 0 || width > MAX_SOURCE_WIDTH || height > MAX_SOURCE_HEIGHT {
		return Err("Selected screen or window is too large to share");
	}
	// Windows 11 keeps a per-application consent; an application that never asks is denied and
	// the Settings page lists no request. Asking here shows the system prompt once.
	request_access(&cancel)?;
	// The item conversion can still refuse the source (a protected window, for example).
	item.probe()?;
	let flags = Flags {
		frames,
		stop,
		pending,
		next_frame: Instant::now(),
		interval: Duration::from_secs_f64(1.0 / f64::from(settings.fps)),
		quality,
		duplicated,
		epoch,
	};
	let cursor =
		if settings.cursor && GraphicsCaptureApi::is_cursor_settings_supported().unwrap_or(false) {
			CursorCaptureSettings::WithCursor
		} else if settings.cursor {
			CursorCaptureSettings::Default
		} else {
			CursorCaptureSettings::WithoutCursor
		};
	// An unset interval lets Windows batch pointer-only updates away from the frame rate.
	// Serein Mods: back to upstream's 1 ms. A longer minimum (0124/0125) skipped game frames
	// that arrived just early, which made fullscreen games choppy; pacing happens per picture.
	let minimum_update = if GraphicsCaptureApi::is_minimum_update_interval_supported().unwrap_or(false)
	{
		MinimumUpdateIntervalSettings::Custom(Duration::from_millis(1))
	} else {
		MinimumUpdateIntervalSettings::Default
	};
	let native = Settings::new(
		item,
		cursor,
		// Hide the border where supported; older Windows must keep the system default.
		if GraphicsCaptureApi::is_border_settings_supported().unwrap_or(false) {
			DrawBorderSettings::WithoutBorder
		} else {
			DrawBorderSettings::Default
		},
		SecondaryWindowSettings::Default,
		minimum_update,
		DirtyRegionSettings::Default,
		ColorFormat::Bgra8,
		flags,
	);
	let control = Handler::start_free_threaded(native).map_err(|error| start_failure(&error))?;
	Ok(Capture {
		fallback: None,
		control: Some(control),
		audio: None,
		_priority: ProcessPriority::raise(),
	})
}

impl Drop for Capture {
	fn drop(&mut self) {
		self.audio.take();
		self.fallback.take();
		if let Some(control) = self.control.take() {
			let _ = control.stop();
		}
	}
}

/// `E_ACCESSDENIED`; Windows 11's "Screenshots and screen recording" privacy setting returns it.
const ACCESS_DENIED: u32 = 0x8007_0005;
/// Windows 11 blocks programmatic capture for applications the owner has not allowed.
const DENIED: &str = "Windows blocked screen capture for this app; allow it in Settings, Privacy & security, Screenshots and screen recording";
/// How often a pending consent wait checks whether the share was cancelled.
const CONSENT_POLL: Duration = Duration::from_millis(50);

/// Asks Windows for the programmatic capture consent this application needs.
///
/// The consent is per application: an application that never asks is denied outright and the
/// Settings page lists no request. The call shows the system prompt once; the wait stays
/// cancellable so a share stopped while the prompt is open releases the worker at once.
fn request_access(stop: &AtomicBool) -> Result<(), &'static str> {
	use windows::Graphics::Capture::{GraphicsCaptureAccess, GraphicsCaptureAccessKind};
	use windows::Security::Authorization::AppCapabilityAccess::AppCapabilityAccessStatus;
	use windows_future::AsyncStatus;
	// SAFETY: WinRT activation needs an initialized apartment on this worker thread. Only the
	// consent call below decides the outcome, so an already-initialized mode is harmless.
	#[allow(unsafe_code)]
	unsafe {
		let _ = windows::Win32::System::WinRT::RoInitialize(
			windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
		);
	}
	let Ok(operation) =
		GraphicsCaptureAccess::RequestAccessAsync(GraphicsCaptureAccessKind::Programmatic)
	else {
		// Builds without the consent API report their decision through the capture item instead.
		return Ok(());
	};
	while operation.Status() == Ok(AsyncStatus::Started) {
		if stop.load(Ordering::Acquire) {
			return Err("Screen sharing was cancelled");
		}
		std::thread::sleep(CONSENT_POLL);
	}
	match operation.GetResults() {
		Ok(status) if status == AppCapabilityAccessStatus::Allowed => Ok(()),
		// A decision the owner made is the only answer this call can be trusted with: an
		// unpackaged executable reports NotDeclaredByApp even where capture is already allowed,
		// and that decision still belongs to the capture item.
		Ok(status)
			if status == AppCapabilityAccessStatus::DeniedByUser
				|| status == AppCapabilityAccessStatus::DeniedBySystem =>
		{
			Err(DENIED)
		}
		_ => Ok(()),
	}
}

/// The item conversion is the first place Windows reports the privacy decision.
fn capture_refusal(code: u32) -> &'static str {
	if code == ACCESS_DENIED {
		DENIED
	} else {
		"Screen capture could not be started"
	}
}

fn start_failure(
	error: &windows_capture::capture::GraphicsCaptureApiError<&'static str>,
) -> &'static str {
	use windows_capture::{capture::GraphicsCaptureApiError as Error, graphics_capture_api};
	match error {
		Error::GraphicsCaptureApiError(graphics_capture_api::Error::WindowsError(windows))
			if windows.code().0 as u32 == ACCESS_DENIED =>
		{
			DENIED
		}
		Error::DirectXError(_) => "The graphics driver could not start screen capture",
		Error::FailedToInitWinRT
		| Error::FailedToCreateDispatcherQueueController
		| Error::FailedToShutdownDispatcherQueue
		| Error::FailedToSetDispatcherQueueCompletedHandler
		| Error::FailedToRunMessageLoop
		| Error::FailedToStartCaptureThread
		| Error::FailedToJoinThread => "Windows could not start its screen-capture service",
		Error::ItemConvertFailed => "The selected screen or window cannot be captured",
		Error::GraphicsCaptureApiError(graphics_capture_api::Error::Unsupported) => {
			"Windows Graphics Capture is unavailable on this Windows build"
		}
		Error::GraphicsCaptureApiError(_) => "Windows refused to start screen capture",
		Error::NewHandlerError(_) | Error::FrameHandlerError(_) => {
			"Screen capture could not be started"
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn quality(width: u32, height: u32) -> CaptureSettings {
		CaptureSettings {
			source: SourceId::Window(1),
			width,
			height,
			fps: 30,
			cursor: true,
			audio: false,
		}
	}

	#[test]
	fn a_source_over_the_budget_shares_at_the_selected_quality() {
		let settings = quality(1280, 720);
		// A maximized window on a 4K display also measures its border and title bar, so its
		// rectangle is over the budget while its picture is not: it is fitted, not refused.
		assert_eq!(shared_picture(settings, 3856, 2176), (1276, 720));
		// A 4K window plus its title bar keeps its full width and loses the chrome.
		assert_eq!(
			shared_picture(quality(3840, 2160), 3840, 2191),
			(3786, 2160)
		);
		// A larger display scales into the same bound.
		assert_eq!(shared_picture(settings, 5120, 2880), (1280, 720));
		// A picture inside the budget keeps its captured size, chrome or not.
		assert_eq!(shared_picture(settings, 1920, 1080), (1920, 1080));
		assert_eq!(shared_picture(settings, 3840, 2160), (3840, 2160));
	}
}
