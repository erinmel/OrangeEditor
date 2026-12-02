//! Media Foundation: camera enumeration and capture through device sources, and file
//! decoding through the source reader. Every call runs on a thread this module starts
//! and initializes for COM, so callers on any apartment, including a UI thread, are safe.
#![allow(unsafe_code)]

use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use windows::Win32::Media::MediaFoundation::{
    IMFActivate, IMFAttributes, IMFMediaSource, IMFMediaType, IMFSample, IMFSourceReader,
    MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, MF_E_HW_MFT_FAILED_START_STREAMING,
    MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_DEFAULT_STRIDE,
    MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_PD_DURATION,
    MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, MF_SOURCE_READER_ALL_STREAMS,
    MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_AUDIO_STREAM,
    MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED,
    MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR, MF_VERSION, MFAudioFormat_Float,
    MFCreateAttributes, MFCreateMediaType, MFCreateSourceReaderFromMediaSource,
    MFCreateSourceReaderFromURL, MFEnumDeviceSources, MFMediaType_Audio, MFMediaType_Video,
    MFSTARTUP_FULL, MFShutdown, MFStartup, MFVideoFormat_MJPG, MFVideoFormat_NV12,
    MFVideoFormat_RGB32, MFVideoFormat_YUY2,
};
use windows::Win32::Media::MediaFoundation::{
    MF_MT_GEOMETRIC_APERTURE, MF_MT_MINIMUM_DISPLAY_APERTURE, MF_SOURCE_READER_MEDIASOURCE,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows_core::{GUID, HSTRING, PWSTR};

use crate::convert::{bgrx_to_rgba, fit_into, mono_resampled};
use crate::{
    CameraInfo, CameraMode, CameraOptions, DecodeOptions, Feed, Frame, MediaError, VideoPreview,
};

const FIRST_VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
const FIRST_AUDIO: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
const ALL_STREAMS: u32 = MF_SOURCE_READER_ALL_STREAMS.0 as u32;
/// Media Foundation times are in 100-nanosecond units.
const TICKS_PER_SECOND: f64 = 10_000_000.0;

fn system(operation: &'static str) -> impl FnOnce(windows_core::Error) -> MediaError {
    move |error| MediaError::System {
        operation,
        detail: error.message(),
    }
}

/// COM in the multithreaded apartment and Media Foundation, for the current thread.
struct Session {
    com: bool,
}

impl Session {
    fn start() -> Result<Self, MediaError> {
        // SAFETY: called once per thread before any COM call on it. A thread already in
        // another apartment keeps it (RPC_E_CHANGED_MODE) and is not uninitialized here.
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        // SAFETY: MFStartup has no preconditions beyond COM, which is initialized above.
        if let Err(error) = unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) } {
            if com {
                // SAFETY: balances the successful CoInitializeEx above.
                unsafe { CoUninitialize() };
            }
            return Err(system("Starting Media Foundation")(error));
        }
        Ok(Self { com })
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: balances the successful MFStartup of this session; every Media
        // Foundation object of the thread was released before the session drops.
        let _ = unsafe { MFShutdown() };
        if self.com {
            // SAFETY: balances the successful CoInitializeEx of this thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// Runs `work` on a fresh thread with its own session and waits for the answer.
pub(crate) fn on_worker<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, MediaError> + Send + 'static,
) -> Result<T, MediaError> {
    std::thread::spawn(move || {
        let _session = Session::start()?;
        work()
    })
    .join()
    .unwrap_or_else(|_| {
        Err(MediaError::System {
            operation: "Media worker",
            detail: "the worker thread panicked".into(),
        })
    })
}

fn attributes(count: u32) -> Result<IMFAttributes, MediaError> {
    let mut attributes = None;
    // SAFETY: the out pointer refers to a live local that receives an owned reference.
    unsafe { MFCreateAttributes(&mut attributes, count) }
        .map_err(system("Creating media attributes"))?;
    attributes.ok_or(MediaError::System {
        operation: "Creating media attributes",
        detail: "no attribute store was returned".into(),
    })
}

/// The video capture devices, as activation objects.
fn devices() -> Result<Vec<IMFActivate>, MediaError> {
    let filter = attributes(1)?;
    // SAFETY: both GUIDs are static constants that outlive the call.
    unsafe {
        filter.SetGUID(
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
        )
    }
    .map_err(system("Listing cameras"))?;
    let mut array: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut count = 0_u32;
    // SAFETY: the out pointers refer to live locals; on success Windows hands over an
    // array of `count` activation objects allocated with CoTaskMemAlloc.
    unsafe { MFEnumDeviceSources(&filter, &mut array, &mut count) }
        .map_err(system("Listing cameras"))?;
    let mut devices = Vec::with_capacity(count as usize);
    if !array.is_null() {
        for index in 0..count as usize {
            // SAFETY: `index` is below `count`, so the element lies in the array, and
            // taking it moves the reference it owns into the vector exactly once.
            if let Some(device) = unsafe { (*array.add(index)).take() } {
                devices.push(device);
            }
        }
        // SAFETY: the array came from CoTaskMemAlloc and every element was moved out.
        unsafe { CoTaskMemFree(Some(array.cast_const().cast())) };
    }
    Ok(devices)
}

fn string(attributes: &IMFAttributes, key: &GUID) -> Result<String, MediaError> {
    let mut value = PWSTR::null();
    let mut length = 0_u32;
    // SAFETY: `key` outlives the call and the out pointers refer to live locals; Windows
    // allocates the string with CoTaskMemAlloc.
    unsafe { attributes.GetAllocatedString(key, &mut value, &mut length) }
        .map_err(system("Reading a device name"))?;
    // SAFETY: on success `value` is a valid null-terminated UTF-16 string.
    let text = unsafe { value.to_string() }.unwrap_or_default();
    // SAFETY: the string came from CoTaskMemAlloc and is not used after this.
    unsafe { CoTaskMemFree(Some(value.0.cast_const().cast())) };
    Ok(text)
}

pub(crate) fn cameras() -> Result<Vec<CameraInfo>, MediaError> {
    on_worker(|| {
        devices()?
            .iter()
            .map(|device| {
                Ok(CameraInfo {
                    name: string(device, &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME)?,
                    id: string(
                        device,
                        &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK,
                    )?,
                })
            })
            .collect()
    })
}

/// Attributes that let the reader decode and convert to RGB32 for us.
fn reader_attributes() -> Result<IMFAttributes, MediaError> {
    let attributes = attributes(2)?;
    // SAFETY: the GUIDs are static constants. Software transforms keep capture and
    // decoding independent of GPU decoder availability.
    unsafe {
        attributes
            .SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)
            .and_then(|()| attributes.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 0))
    }
    .map_err(system("Configuring the media reader"))?;
    Ok(attributes)
}

/// Reads only `stream`, which must exist.
fn select_only(reader: &IMFSourceReader, stream: u32) -> windows_core::Result<()> {
    // SAFETY: the stream constants are valid selectors for any reader.
    unsafe {
        reader.SetStreamSelection(ALL_STREAMS, false)?;
        reader.SetStreamSelection(stream, true)
    }
}

/// The size and row stride of RGB32 frames from `reader`'s first video stream.
#[derive(Clone, Copy)]
struct Layout {
    width: usize,
    height: usize,
    stride: isize,
    storage_height: usize,
    origin: [usize; 2],
}

fn rgb32(reader: &IMFSourceReader) -> windows_core::Result<Layout> {
    // SAFETY: the media type is a fresh object and the GUIDs are static constants.
    unsafe {
        let wanted = MFCreateMediaType()?;
        wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        wanted.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
        reader.SetCurrentMediaType(FIRST_VIDEO, None, &wanted)?;
    }
    layout(reader)
}

fn layout(reader: &IMFSourceReader) -> windows_core::Result<Layout> {
    // SAFETY: the reader has a current video type once RGB32 was accepted.
    let current = unsafe { reader.GetCurrentMediaType(FIRST_VIDEO) }?;
    // SAFETY: the GUID is a static constant.
    let size = unsafe { current.GetUINT64(&MF_MT_FRAME_SIZE) }?;
    let (width, height) = ((size >> 32) as usize, (size & 0xffff_ffff) as usize);
    // A missing stride means tightly packed, top-down rows. The attribute holds a
    // signed value; negative means bottom-up.
    // SAFETY: the GUID is a static constant.
    let stride = unsafe { current.GetUINT32(&MF_MT_DEFAULT_STRIDE) }
        .map_or(width as isize * 4, |stride| stride as i32 as isize);
    Ok(Layout {
        width,
        height,
        stride,
        storage_height: height,
        origin: [0, 0],
    })
}

fn display_layout(reader: &IMFSourceReader, mut layout: Layout) -> Layout {
    // SAFETY: both queries use the valid first video stream selector.
    let types = unsafe {
        [
            reader.GetCurrentMediaType(FIRST_VIDEO),
            reader.GetNativeMediaType(FIRST_VIDEO, 0),
        ]
    };
    for media_type in types.iter().filter_map(|result| result.as_ref().ok()) {
        for key in [&MF_MT_GEOMETRIC_APERTURE, &MF_MT_MINIMUM_DISPLAY_APERTURE] {
            // MFVideoArea stores two four-byte MFOffsets followed by a Win32 SIZE.
            let mut area = [0_u8; 16];
            // SAFETY: the key is static and the output buffer is live and sized for MFVideoArea.
            if unsafe { media_type.GetBlob(key, &mut area, None) }.is_err() {
                continue;
            }
            let x = i16::from_le_bytes([area[2], area[3]]);
            let y = i16::from_le_bytes([area[6], area[7]]);
            let width = i32::from_le_bytes([area[8], area[9], area[10], area[11]]);
            let height = i32::from_le_bytes([area[12], area[13], area[14], area[15]]);
            if x >= 0
                && y >= 0
                && width > 0
                && height > 0
                && x as usize + width as usize <= layout.width
                && y as usize + height as usize <= layout.height
            {
                layout.origin = [x as usize, y as usize];
                layout.width = width as usize;
                layout.height = height as usize;
                return layout;
            }
        }
    }
    if let Ok(native) = types[1].as_ref() {
        // SAFETY: the GUID is static. The source can report a smaller visible frame
        // size than the decoder's padded RGB surface.
        if let Ok(size) = unsafe { native.GetUINT64(&MF_MT_FRAME_SIZE) } {
            let (width, height) = ((size >> 32) as usize, (size & 0xffff_ffff) as usize);
            if width > 0 && height > 0 && width <= layout.width && height <= layout.height {
                layout.width = width;
                layout.height = height;
            }
        }
    }
    layout
}

/// Copies one RGB32 sample out as an RGBA frame.
fn frame(sample: &IMFSample, layout: &Layout) -> Option<Frame> {
    // SAFETY: the sample is a live object returned by ReadSample.
    let buffer = unsafe { sample.ConvertToContiguousBuffer() }.ok()?;
    let mut data = std::ptr::null_mut();
    let mut length = 0_u32;
    // SAFETY: the out pointers refer to live locals; the buffer stays locked until the
    // matching Unlock below and is not used after it.
    unsafe { buffer.Lock(&mut data, None, Some(&mut length)) }.ok()?;
    let frame = (!data.is_null())
        .then(|| {
            // SAFETY: while locked, `data` points to `length` readable bytes.
            let bytes = unsafe { std::slice::from_raw_parts(data, length as usize) };
            let top = if layout.stride < 0 {
                layout.storage_height.saturating_sub(1) * layout.stride.unsigned_abs()
            } else {
                0
            };
            let top = top
                .checked_add_signed(layout.stride.checked_mul(layout.origin[1] as isize)?)?
                .checked_add(layout.origin[0].checked_mul(4)?)?;
            bgrx_to_rgba(bytes, layout.width, layout.height, top, layout.stride)
        })
        .flatten();
    // SAFETY: balances the successful Lock above.
    let _ = unsafe { buffer.Unlock() };
    frame
}

/// One read from the reader: its flags, timestamp in seconds and sample.
fn read(
    reader: &IMFSourceReader,
    stream: u32,
) -> windows_core::Result<(i32, f64, Option<IMFSample>)> {
    let mut flags = 0_u32;
    let mut time = 0_i64;
    let mut sample = None;
    // SAFETY: the out pointers refer to live locals; ReadSample is synchronous because
    // no callback was configured.
    unsafe {
        reader.ReadSample(
            stream,
            0,
            None,
            Some(&mut flags),
            Some(&mut time),
            Some(&mut sample),
        )
    }?;
    Ok((flags as i32, time as f64 / TICKS_PER_SECOND, sample))
}

pub(crate) fn capture(
    camera: &CameraInfo,
    options: CameraOptions,
    feed: Arc<Feed>,
    on_frame: Box<dyn Fn() + Send>,
) -> Result<JoinHandle<()>, MediaError> {
    let id = camera.id.clone();
    let (ready, opened) = mpsc::sync_channel(1);
    let thread = std::thread::spawn(move || {
        let opened = Session::start().and_then(|session| {
            let (device, reader) = open_camera(&id)?;
            match camera_layout(&reader, options) {
                Ok(layout) => Ok((session, device, reader, layout)),
                Err(error) => {
                    drop(reader);
                    // SAFETY: releases the device source this thread activated.
                    let _ = unsafe { device.ShutdownObject() };
                    Err(error)
                }
            }
        });
        let (session, device, reader, mut layout) = match opened {
            Ok(opened) => {
                let _ = ready.send(Ok(()));
                opened
            }
            Err(error) => {
                let _ = ready.send(Err(error));
                return;
            }
        };
        while !feed.stop.load(Ordering::Acquire) {
            let (flags, _, sample) = match read(&reader, FIRST_VIDEO) {
                Ok(read) => read,
                Err(error) => {
                    feed.fail(if error.code() == MF_E_HW_MFT_FAILED_START_STREAMING {
                        MediaError::InUse
                    } else {
                        system("Reading the camera")(error)
                    });
                    break;
                }
            };
            if flags & (MF_SOURCE_READERF_ERROR.0 | MF_SOURCE_READERF_ENDOFSTREAM.0) != 0 {
                feed.fail(MediaError::Stopped);
                break;
            }
            if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 != 0
                && let Ok(changed) = layout_of(&reader)
            {
                layout = changed;
            }
            if let Some(image) = sample.as_ref().and_then(|sample| frame(sample, &layout)) {
                let image = if options.mode.is_none()
                    && (image.width > options.max_width || image.height > options.max_height)
                {
                    fit_into(&image, options.max_width, options.max_height, false)
                } else {
                    image
                };
                feed.publish(image);
                on_frame();
            }
        }
        drop(reader);
        // SAFETY: releases the device source this thread activated.
        let _ = unsafe { device.ShutdownObject() };
        drop(device);
        drop(session);
    });
    match opened.recv() {
        Ok(Ok(())) => Ok(thread),
        Ok(Err(error)) => {
            let _ = thread.join();
            Err(error)
        }
        Err(_) => {
            let _ = thread.join();
            Err(MediaError::Stopped)
        }
    }
}

/// Activates the camera with this device path and opens a reader on its video stream.
fn open_camera(id: &str) -> Result<(IMFActivate, IMFSourceReader), MediaError> {
    let device = devices()?
        .into_iter()
        .find(|device| {
            string(
                device,
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK,
            )
            .is_ok_and(|path| path == id)
        })
        .ok_or(MediaError::Stopped)?;
    // SAFETY: activation creates the device's media source for this thread.
    let source: IMFMediaSource =
        unsafe { device.ActivateObject() }.map_err(system("Opening the camera"))?;
    let reader = reader_attributes().and_then(|attributes| {
        // SAFETY: the source and attributes are live objects of this thread.
        let reader = unsafe { MFCreateSourceReaderFromMediaSource(&source, &attributes) }
            .map_err(system("Opening the camera"))?;
        select_only(&reader, FIRST_VIDEO).map_err(system("Opening the camera"))?;
        Ok(reader)
    });
    match reader {
        Ok(reader) => Ok((device, reader)),
        Err(error) => {
            // SAFETY: releases the device source activated above.
            let _ = unsafe { device.ShutdownObject() };
            Err(error)
        }
    }
}

/// One native video type of the camera: its mode and pixel format preference, 2 for
/// uncompressed NV12 or YUY2, 1 for MJPEG and 0 for anything else.
struct NativeType {
    media_type: IMFMediaType,
    mode: CameraMode,
    kind: u8,
}

fn native_types(reader: &IMFSourceReader) -> Vec<NativeType> {
    let mut types = Vec::new();
    for index in 0.. {
        // SAFETY: indexes past the last type return MF_E_NO_MORE_TYPES, which ends the loop.
        let Ok(media_type) = (unsafe { reader.GetNativeMediaType(FIRST_VIDEO, index) }) else {
            break;
        };
        // SAFETY: the GUIDs are static constants.
        let (subtype, size, rate) = unsafe {
            (
                media_type.GetGUID(&MF_MT_SUBTYPE).unwrap_or_default(),
                media_type.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or_default(),
                media_type.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or_default(),
            )
        };
        // Both attributes pack two 32-bit values: width and height, numerator and
        // denominator.
        let mode = CameraMode {
            width: (size >> 32) as u32,
            height: size as u32,
            fps_numerator: (rate >> 32) as u32,
            fps_denominator: rate as u32,
        };
        let kind = match subtype {
            subtype if subtype == MFVideoFormat_NV12 || subtype == MFVideoFormat_YUY2 => 2,
            subtype if subtype == MFVideoFormat_MJPG => 1,
            _ => 0,
        };
        if mode.width > 0 && mode.height > 0 {
            types.push(NativeType {
                media_type,
                mode,
                kind,
            });
        }
    }
    types
}

pub(crate) fn camera_modes(camera: &CameraInfo) -> Result<Vec<CameraMode>, MediaError> {
    let id = camera.id.clone();
    on_worker(move || {
        let (device, reader) = open_camera(&id)?;
        let modes = native_types(&reader)
            .into_iter()
            .map(|native| native.mode)
            .collect();
        drop(reader);
        // SAFETY: releases the device source this worker activated.
        let _ = unsafe { device.ShutdownObject() };
        Ok(modes)
    })
}

fn layout_of(reader: &IMFSourceReader) -> windows_core::Result<Layout> {
    layout(reader)
}

pub(crate) fn decode(
    path: &Path,
    options: DecodeOptions,
) -> Result<(Vec<u8>, Vec<f32>), MediaError> {
    let url = HSTRING::from(path.as_os_str());
    on_worker(move || {
        let frames = decode_video(&url, options)?;
        let count = frames.len() / (options.width * options.height * 4).max(1);
        let mut audio = decode_audio(&url, options).unwrap_or_default();
        if !audio.is_empty() {
            audio.resize(
                (count as f32 / options.fps * options.audio_rate as f32) as usize,
                0.0,
            );
        }
        Ok((frames, audio))
    })
}

fn open_file(url: &HSTRING) -> Result<IMFSourceReader, MediaError> {
    let attributes = reader_attributes()?;
    // SAFETY: the URL and attributes outlive the call.
    unsafe { MFCreateSourceReaderFromURL(url, &attributes) }
        .map_err(system("Opening the video file"))
}

pub(crate) fn preview(
    path: &Path,
    max_seconds: f32,
    audio_rate: u32,
    on_frame: impl Fn() + Send + 'static,
) -> Result<VideoPreview, MediaError> {
    let url = HSTRING::from(path.as_os_str());
    let (wake, requests) = mpsc::sync_channel(1);
    let (ready, opened) = mpsc::sync_channel(1);
    let request = Arc::new(Mutex::new(f32::NAN));
    let latest = Arc::new(Mutex::new(None));
    let seek = Arc::clone(&request);
    let output = Arc::clone(&latest);
    std::thread::spawn(move || {
        let open = || {
            let session = Session::start()?;
            let reader = open_file(&url)?;
            select_only(&reader, FIRST_VIDEO).map_err(|_| MediaError::NoVideo)?;
            let layout = display_layout(&reader, rgb32(&reader).map_err(|_| MediaError::NoVideo)?);
            // SAFETY: the media-source selector queries a static attribute on this reader.
            let duration = unsafe {
                reader.GetPresentationAttribute(
                    MF_SOURCE_READER_MEDIASOURCE.0 as u32,
                    &MF_PD_DURATION,
                )
            }
            .map_err(system("Reading video duration"))?;
            let duration = ((u64::try_from(&duration).map_err(system("Reading video duration"))?
                as f64
                / TICKS_PER_SECOND) as f32)
                .min(max_seconds.max(0.0));
            let audio = decode_audio(
                &url,
                DecodeOptions {
                    max_seconds: duration,
                    audio_rate,
                    fps: 1.0,
                    width: 0,
                    height: 0,
                },
            )
            .unwrap_or_default();
            Ok((session, reader, layout, duration, audio))
        };
        let (_session, reader, layout, duration, audio) = match open() {
            Ok(state) => state,
            Err(error) => {
                let _ = ready.send(Err(error));
                return;
            }
        };
        if ready.send(Ok((duration, audio))).is_err() {
            return;
        }
        let mut cursor = PreviewCursor {
            layout,
            previous: None,
            next: None,
            ended: false,
        };
        while requests.recv().is_ok() {
            let Ok(seconds) = seek.lock().map(|time| f64::from(*time)) else {
                break;
            };
            match cursor.show(&reader, seconds) {
                Ok(None) => continue,
                result => {
                    if let Ok(mut slot) = output.lock() {
                        *slot = result.transpose();
                    }
                    on_frame();
                }
            }
        }
    });
    let (duration, audio) = opened.recv().map_err(|_| MediaError::Stopped)??;
    Ok(VideoPreview {
        duration,
        audio,
        audio_rate,
        request,
        wake,
        latest,
    })
}

type VideoSample = (f64, IMFSample, Layout);

struct PreviewCursor {
    layout: Layout,
    previous: Option<VideoSample>,
    next: Option<VideoSample>,
    ended: bool,
}

impl PreviewCursor {
    fn show(
        &mut self,
        reader: &IMFSourceReader,
        seconds: f64,
    ) -> Result<Option<Frame>, MediaError> {
        if self
            .previous
            .as_ref()
            .is_some_and(|(time, _, _)| seconds < *time || seconds > *time + 1.0)
        {
            let position = PROPVARIANT::from((seconds * TICKS_PER_SECOND) as i64);
            // SAFETY: GUID_NULL selects presentation time, and position is a live VT_I8 value.
            unsafe { reader.SetCurrentPosition(&GUID::default(), &position) }
                .map_err(system("Seeking the video"))?;
            self.previous = None;
            self.next = None;
            self.ended = false;
        }
        let mut changed = self.previous.is_none();
        loop {
            if let Some((time, _, _)) = &self.next {
                if *time > seconds && self.previous.is_some() {
                    break;
                }
                self.previous = self.next.take();
                changed = true;
            }
            if self.ended {
                break;
            }
            let (flags, time, sample) =
                read(reader, FIRST_VIDEO).map_err(system("Decoding the video"))?;
            if flags & MF_SOURCE_READERF_ERROR.0 != 0 {
                return Err(MediaError::NoVideo);
            }
            if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 != 0 {
                self.layout = display_layout(
                    reader,
                    layout_of(reader).map_err(system("Decoding the video"))?,
                );
            }
            self.ended = flags & MF_SOURCE_READERF_ENDOFSTREAM.0 != 0;
            self.next = sample.map(|sample| (time, sample, self.layout));
        }
        if !changed {
            return Ok(None);
        }
        self.previous
            .as_ref()
            .and_then(|(_, sample, layout)| frame(sample, layout))
            .map(Some)
            .ok_or(MediaError::NoVideo)
    }
}

fn decode_video(url: &HSTRING, options: DecodeOptions) -> Result<Vec<u8>, MediaError> {
    let reader = open_file(url)?;
    select_only(&reader, FIRST_VIDEO).map_err(|_| MediaError::NoVideo)?;
    let mut layout = rgb32(&reader).map_err(|_| MediaError::NoVideo)?;
    let fps = f64::from(options.fps.max(1.0));
    let limit = f64::from(options.max_seconds.max(0.0));
    let mut frames = Vec::new();
    let mut target = 0_u32;
    // The newest decoded frame, letterboxed once it is first needed.
    let mut previous: Option<(f64, IMFSample, Layout)> = None;
    let mut converted: Option<Frame> = None;
    let emit = |frames: &mut Vec<u8>,
                previous: &Option<(f64, IMFSample, Layout)>,
                converted: &mut Option<Frame>| {
        if converted.is_none()
            && let Some((_, sample, layout)) = previous
            && let Some(image) = frame(sample, layout)
        {
            *converted = Some(fit_into(&image, options.width, options.height, true));
        }
        if let Some(image) = converted {
            frames.extend_from_slice(&image.rgba);
        }
    };
    loop {
        let (flags, time, sample) =
            read(&reader, FIRST_VIDEO).map_err(system("Decoding the video"))?;
        if flags & MF_SOURCE_READERF_ERROR.0 != 0 {
            break;
        }
        if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 != 0 {
            layout = layout_of(&reader).map_err(system("Decoding the video"))?;
        }
        let ended = flags & MF_SOURCE_READERF_ENDOFSTREAM.0 != 0;
        let Some(sample) = sample else {
            if ended {
                break;
            }
            continue;
        };
        let time = time.min(limit);
        while f64::from(target) / fps < time {
            if previous.is_none() {
                break;
            }
            emit(&mut frames, &previous, &mut converted);
            target += 1;
        }
        previous = Some((time, sample, layout));
        converted = None;
        if ended || time >= limit {
            break;
        }
    }
    let last = previous.as_ref().map_or(0.0, |(time, _, _)| *time);
    while f64::from(target) / fps <= last && f64::from(target) / fps < limit || target == 0 {
        if previous.is_none() {
            return Err(MediaError::NoVideo);
        }
        emit(&mut frames, &previous, &mut converted);
        target += 1;
    }
    Ok(frames)
}

fn decode_audio(url: &HSTRING, options: DecodeOptions) -> Result<Vec<f32>, MediaError> {
    let reader = open_file(url)?;
    select_only(&reader, FIRST_AUDIO).map_err(system("Decoding audio"))?;
    // SAFETY: the media type is a fresh object and the GUIDs are static constants. The
    // reader fills in the rate and channels of the decoded stream.
    let current = unsafe {
        let wanted = MFCreateMediaType().map_err(system("Decoding audio"))?;
        wanted
            .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)
            .map_err(system("Decoding audio"))?;
        wanted
            .SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)
            .map_err(system("Decoding audio"))?;
        reader
            .SetCurrentMediaType(FIRST_AUDIO, None, &wanted)
            .map_err(system("Decoding audio"))?;
        reader
            .GetCurrentMediaType(FIRST_AUDIO)
            .map_err(system("Decoding audio"))?
    };
    // SAFETY: the GUIDs are static constants.
    let (channels, rate) = unsafe {
        (
            current.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).unwrap_or(1),
            current
                .GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)
                .unwrap_or(options.audio_rate),
        )
    };
    let limit = f64::from(options.max_seconds.max(0.0));
    let mut interleaved = Vec::new();
    loop {
        let (flags, time, sample) = read(&reader, FIRST_AUDIO).map_err(system("Decoding audio"))?;
        if let Some(sample) = sample {
            // SAFETY: the sample is a live object returned by ReadSample.
            let buffer =
                unsafe { sample.ConvertToContiguousBuffer() }.map_err(system("Decoding audio"))?;
            let mut data = std::ptr::null_mut();
            let mut length = 0_u32;
            // SAFETY: the out pointers refer to live locals; unlocked right after use.
            unsafe { buffer.Lock(&mut data, None, Some(&mut length)) }
                .map_err(system("Decoding audio"))?;
            if !data.is_null() {
                // SAFETY: while locked, `data` points to `length` readable bytes.
                let bytes = unsafe { std::slice::from_raw_parts(data, length as usize) };
                interleaved.extend(
                    bytes
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|bytes| f32::from_le_bytes(*bytes)),
                );
            }
            // SAFETY: balances the successful Lock above.
            let _ = unsafe { buffer.Unlock() };
        }
        if flags & (MF_SOURCE_READERF_ERROR.0 | MF_SOURCE_READERF_ENDOFSTREAM.0) != 0
            || time >= limit
        {
            break;
        }
    }
    let mut mono = mono_resampled(&interleaved, channels as usize, rate, options.audio_rate);
    mono.truncate((limit * f64::from(options.audio_rate)) as usize);
    Ok(mono)
}

/// Prefers a smooth preview and then detail within its upload budget. MJPEG is
/// a useful option on USB cameras that only offer HD at 30 fps with compression. An
/// explicit mode is used exactly or not at all.
fn camera_layout(reader: &IMFSourceReader, options: CameraOptions) -> Result<Layout, MediaError> {
    let choose = system("Choosing a camera format");
    let mut types = native_types(reader);
    if let Some(mode) = options.mode {
        types.retain(|native| native.mode.same_as(&mode));
        if types.is_empty() {
            return Err(MediaError::UnsupportedMode(mode));
        }
        types.sort_by_key(|native| std::cmp::Reverse(native.kind));
        let mut failure = None;
        for native in types {
            // SAFETY: this is one of the stream's native types.
            let accepted =
                unsafe { reader.SetCurrentMediaType(FIRST_VIDEO, None, &native.media_type) }
                    .and_then(|()| rgb32(reader));
            match accepted {
                Ok(layout) => return Ok(layout),
                Err(error) => failure = Some(error),
            }
        }
        return Err(failure.map_or(MediaError::UnsupportedMode(mode), choose));
    }
    let native = options == CameraOptions::NATIVE;
    let mut ranked: Vec<_> = types
        .into_iter()
        .map(|native| {
            let rank = camera_mode_rank(
                options,
                native.mode.width as usize,
                native.mode.height as usize,
                (u64::from(native.mode.fps_numerator) << 32)
                    | u64::from(native.mode.fps_denominator),
                native.kind,
            );
            (rank, native.media_type)
        })
        .collect();
    ranked.sort_by_key(|(rank, _)| std::cmp::Reverse(camera_mode_key(native, *rank)));
    for (_, native) in ranked {
        // SAFETY: this is one of the stream's native types.
        if unsafe { reader.SetCurrentMediaType(FIRST_VIDEO, None, &native) }.is_ok()
            && let Ok(layout) = rgb32(reader)
        {
            return Ok(layout);
        }
    }
    rgb32(reader).map_err(choose)
}

type CameraModeRank = (bool, bool, u64, usize, u8, u64);

/// The order of automatic choices. At native size smooth motion still comes first, so
/// a slow still-photo mode never wins over a smaller video mode; among smooth modes the
/// most pixels win, then the usual ranking.
fn camera_mode_key(native: bool, rank: CameraModeRank) -> (bool, usize, CameraModeRank) {
    if native {
        (rank.0, rank.3, rank)
    } else {
        (false, 0, rank)
    }
}

fn camera_mode_rank(
    options: CameraOptions,
    width: usize,
    height: usize,
    rate: u64,
    kind: u8,
) -> CameraModeRank {
    let fps_milli = (rate >> 32) * 1000 / (rate & 0xffff_ffff).max(1);
    // Treat 29.97 fps as nominal 30 fps, and prefer a smaller upload for oversized modes.
    let cadence = if fps_milli >= 29_900 {
        30_000
    } else {
        fps_milli
    };
    let fits = width <= options.max_width && height <= options.max_height;
    let pixels = width.saturating_mul(height);
    let detail = if fits { pixels } else { usize::MAX - pixels };
    (
        fps_milli >= 23_900,
        fits,
        cadence,
        detail,
        kind,
        u64::MAX - fps_milli.abs_diff(30_000),
    )
}

#[test]
fn camera_mode_ranking_prefers_motion_and_then_hd_detail() {
    let rank = |width, height, numerator: u64, denominator: u64, kind| {
        camera_mode_rank(
            CameraOptions::default(),
            width,
            height,
            (numerator << 32) | denominator,
            kind,
        )
    };
    assert!(rank(1280, 720, 30_000, 1001, 1) > rank(640, 480, 30, 1, 2));
    assert!(rank(640, 480, 30, 1, 2) > rank(1280, 720, 15, 1, 2));
    assert!(rank(1280, 720, 30, 1, 2) > rank(1280, 720, 30, 1, 1));
    assert!(rank(1280, 720, 30, 1, 1) > rank(1920, 1080, 30, 1, 1));
    assert!(rank(1920, 1080, 30, 1, 1) > rank(1280, 720, 5, 1, 2));

    let native = |width, height, numerator: u64, denominator: u64, kind| {
        camera_mode_key(
            true,
            camera_mode_rank(
                CameraOptions::NATIVE,
                width,
                height,
                (numerator << 32) | denominator,
                kind,
            ),
        )
    };
    // A C920 offers a 2560x1472 still mode at about 2 fps; full resolution must keep
    // motion and pick 1080p at 30 fps instead.
    assert!(native(1920, 1080, 30, 1, 1) > native(2560, 1472, 2, 1, 2));
    assert!(native(1920, 1080, 30, 1, 1) > native(1280, 720, 30, 1, 2));
    assert!(native(1920, 1080, 30, 1, 2) > native(1920, 1080, 30, 1, 1));
    // With no smooth mode at all, the largest slow mode is still the native choice.
    assert!(native(2560, 1472, 2, 1, 2) > native(1920, 1080, 15, 1, 2));
}

#[test]
#[cfg(all(windows, feature = "video-smoke"))]
fn native_video_preview_keeps_resolution_and_frame_time_when_seeking() {
    let path = std::env::var_os("ORANGE_VIDEO_SMOKE_FILE").expect("smoke-test video file");
    let (send, wake) = mpsc::channel();
    let preview = VideoPreview::open(Path::new(&path), 2.0, 48_000, move || {
        let _ = send.send(());
    })
    .unwrap();
    let take = |time| {
        preview.request(time);
        wake.recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        let frame = preview.take_frame().unwrap().unwrap();
        assert_eq!([frame.width, frame.height], [1920, 1080]);
        frame
    };
    let first = take(0.0);
    let second = take(0.04);
    assert_ne!(first.rgba, second.rgba);
    let later = take(1.5);
    assert_ne!(first.rgba, later.rgba);
    assert_eq!(take(0.0).rgba, first.rgba);
}
