//! Cameras on Linux, through the kernel's video devices (V4L2) directly:
//! memory-mapped capture of Motion JPEG or YUYV pictures.
//!
//! The kernel's structures are kept as byte buffers of their exact size
//! (from `linux/videodev2.h` on 64-bit systems) with fields read and
//! written at their offsets, so no C headers are needed to build. The
//! sizes are part of each request's number, and the tests check those
//! numbers against the header's.

// Talking to the kernel (open, ioctl, mmap, poll) is unsafe by nature;
// each block says why it holds.
#![allow(unsafe_code)]

use std::ffi::CString;
use std::time::{Duration, Instant};

use crate::{CameraInfo, Error, Frame, Request, convert};

/// A kernel structure: `N` bytes, aligned as the kernel's are (the unions
/// in some hold pointers).
#[repr(C, align(8))]
struct Raw<const N: usize>([u8; N]);

impl<const N: usize> Raw<N> {
    fn new() -> Raw<N> {
        Raw([0; N])
    }

    fn u32(&self, at: usize) -> u32 {
        u32::from_ne_bytes(self.0[at..at + 4].try_into().expect("4 bytes"))
    }

    fn set_u32(&mut self, at: usize, value: u32) {
        self.0[at..at + 4].copy_from_slice(&value.to_ne_bytes());
    }

    /// A string field `len` bytes long at `at`.
    fn text(&self, at: usize, len: usize) -> String {
        let bytes = &self.0[at..at + len];
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(len);
        String::from_utf8_lossy(&bytes[..end]).into_owned()
    }
}

// Structure sizes and field offsets (64-bit).
const CAPABILITY: usize = 104;
const FMTDESC: usize = 64;
const FORMAT: usize = 208;
const REQUESTBUFFERS: usize = 20;
const BUFFER: usize = 88;
const STREAMPARM: usize = 204;
const FRMSIZEENUM: usize = 44;

const fn request(dir: u64, nr: u64, size: usize) -> u64 {
    (dir << 30) | ((size as u64) << 16) | ((b'V' as u64) << 8) | nr
}
const READ: u64 = 2;
const WRITE: u64 = 1;
const QUERYCAP: u64 = request(READ, 0, CAPABILITY);
const ENUM_FMT: u64 = request(READ | WRITE, 2, FMTDESC);
const S_FMT: u64 = request(READ | WRITE, 5, FORMAT);
const REQBUFS: u64 = request(READ | WRITE, 8, REQUESTBUFFERS);
const QUERYBUF: u64 = request(READ | WRITE, 9, BUFFER);
const QBUF: u64 = request(READ | WRITE, 15, BUFFER);
const DQBUF: u64 = request(READ | WRITE, 17, BUFFER);
const STREAMON: u64 = request(WRITE, 18, 4);
const STREAMOFF: u64 = request(WRITE, 19, 4);
const S_PARM: u64 = request(READ | WRITE, 22, STREAMPARM);
const ENUM_FRAMESIZES: u64 = request(READ | WRITE, 74, FRMSIZEENUM);

const CAPTURE: u32 = 1; // V4L2_BUF_TYPE_VIDEO_CAPTURE
const MMAP: u32 = 1; // V4L2_MEMORY_MMAP
const CAP_VIDEO_CAPTURE: u32 = 0x1;
const CAP_STREAMING: u32 = 0x0400_0000;
const CAP_DEVICE_CAPS: u32 = 0x8000_0000;
const FRMSIZE_DISCRETE: u32 = 1;

const fn fourcc(code: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*code)
}
const MJPG: u32 = fourcc(b"MJPG");
const YUYV: u32 = fourcc(b"YUYV");

/// How many buffers the kernel fills in turn.
const BUFFERS: u32 = 4;

/// An open device file, closed when dropped.
struct Device(libc::c_int);

impl Device {
    fn open(path: &str) -> Option<Device> {
        let path = CString::new(path).ok()?;
        // SAFETY: `path` is a valid C string; open has no other inputs.
        let fd = unsafe {
            libc::open(
                path.as_ptr(),
                libc::O_RDWR | libc::O_NONBLOCK | libc::O_CLOEXEC,
            )
        };
        (fd >= 0).then_some(Device(fd))
    }

    /// Runs a request on `value`, retrying when a signal interrupts it.
    fn ioctl<const N: usize>(&self, request: u64, value: &mut Raw<N>) -> std::io::Result<()> {
        loop {
            // SAFETY: `value` is a live, writable buffer of the exact size
            // the request's number says (the size is encoded in it).
            let r = unsafe { libc::ioctl(self.0, request as _, value.0.as_mut_ptr()) };
            if r >= 0 {
                return Ok(());
            }
            let e = std::io::Error::last_os_error();
            if e.raw_os_error() != Some(libc::EINTR) {
                return Err(e);
            }
        }
    }

    /// What the device can do: (card name, capabilities).
    fn capabilities(&self) -> Option<(String, u32)> {
        let mut cap = Raw::<CAPABILITY>::new();
        self.ioctl(QUERYCAP, &mut cap).ok()?;
        let all = cap.u32(84);
        let caps = if all & CAP_DEVICE_CAPS != 0 {
            cap.u32(88)
        } else {
            all
        };
        Some((cap.text(16, 32), caps))
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: the descriptor is ours and closed once.
        unsafe { libc::close(self.0) };
    }
}

pub fn cameras() -> Vec<CameraInfo> {
    let Ok(entries) = std::fs::read_dir("/dev") else {
        return Vec::new();
    };
    let mut found: Vec<(u32, CameraInfo)> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let number: u32 = name.strip_prefix("video")?.parse().ok()?;
            let path = format!("/dev/{name}");
            let (card, caps) = Device::open(&path)?.capabilities()?;
            // Each webcam also shows a metadata device with no pictures.
            let info = CameraInfo {
                id: path,
                name: card,
            };
            (caps & CAP_VIDEO_CAPTURE != 0 && caps & CAP_STREAMING != 0).then_some((number, info))
        })
        .collect();
    found.sort_by_key(|(n, _)| *n);
    found.into_iter().map(|(_, c)| c).collect()
}

/// One memory-mapped buffer.
struct Mapped {
    at: *mut libc::c_void,
    len: usize,
}

pub struct Camera {
    // Unmapped and stopped in Drop before the device closes (fields drop
    // after Drop::drop).
    device: Device,
    buffers: Vec<Mapped>,
    format: u32,
    width: u32,
    height: u32,
    frame_rate: (u32, u32),
    opened: Instant,
}

// SAFETY: the mapped buffers belong to this camera alone and are only read
// through `&mut self`.
unsafe impl Send for Camera {}

fn busy(what: &str, e: std::io::Error) -> Error {
    Error::Busy(format!("{what}: {e}"))
}

impl Camera {
    pub fn open(id: &str, want: Request) -> Result<Camera, Error> {
        let device = Device::open(id).ok_or_else(|| Error::NotFound(id.into()))?;
        let (_, caps) = device
            .capabilities()
            .ok_or_else(|| Error::NotFound(id.into()))?;
        if caps & CAP_VIDEO_CAPTURE == 0 || caps & CAP_STREAMING == 0 {
            return Err(Error::NotFound(id.into()));
        }
        // Motion JPEG first: it is how webcams give 720p at 30 a second.
        let formats = formats(&device);
        let format = [MJPG, YUYV]
            .into_iter()
            .find(|f| formats.contains(f))
            .ok_or_else(|| {
                Error::NoFormat(
                    formats
                        .iter()
                        .map(|f| String::from_utf8_lossy(&f.to_le_bytes()).into_owned())
                        .collect::<Vec<_>>()
                        .join(", "),
                )
            })?;
        let (width, height) =
            nearest_size(&sizes(&device, format), want).unwrap_or((want.width, want.height));

        let mut fmt = Raw::<FORMAT>::new();
        fmt.set_u32(0, CAPTURE);
        fmt.set_u32(8, width);
        fmt.set_u32(12, height);
        fmt.set_u32(16, format);
        fmt.set_u32(20, 1); // V4L2_FIELD_NONE
        device
            .ioctl(S_FMT, &mut fmt)
            .map_err(|e| busy("setting the format", e))?;
        let (width, height, format) = (fmt.u32(8), fmt.u32(12), fmt.u32(16));
        if format != MJPG && format != YUYV {
            return Err(Error::NoFormat("the camera changed the format".into()));
        }

        let mut parm = Raw::<STREAMPARM>::new();
        parm.set_u32(0, CAPTURE);
        parm.set_u32(12, 1);
        parm.set_u32(16, want.frame_rate.max(1));
        // Not every camera lets the rate be set; it keeps its own then.
        let frame_rate = match device.ioctl(S_PARM, &mut parm) {
            Ok(()) => (parm.u32(12), parm.u32(16)),
            Err(_) => (1, want.frame_rate),
        };

        let mut req = Raw::<REQUESTBUFFERS>::new();
        req.set_u32(0, BUFFERS);
        req.set_u32(4, CAPTURE);
        req.set_u32(8, MMAP);
        device
            .ioctl(REQBUFS, &mut req)
            .map_err(|e| busy("asking for buffers", e))?;
        let count = req.u32(0);
        if count == 0 {
            return Err(Error::Busy("the camera gave no buffers".into()));
        }
        let mut camera = Camera {
            device,
            buffers: Vec::new(),
            format,
            width,
            height,
            frame_rate,
            opened: Instant::now(),
        };
        for index in 0..count {
            let mut buf = buffer(index);
            camera
                .device
                .ioctl(QUERYBUF, &mut buf)
                .map_err(|e| busy("finding a buffer", e))?;
            let (len, offset) = (buf.u32(72) as usize, buf.u32(64));
            // SAFETY: maps the kernel's buffer `index` as the kernel said
            // (its length and offset); unmapped in Drop.
            let at = unsafe {
                libc::mmap(
                    std::ptr::null_mut(),
                    len,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_SHARED,
                    camera.device.0,
                    libc::off_t::from(offset),
                )
            };
            if at == libc::MAP_FAILED {
                return Err(busy("mapping a buffer", std::io::Error::last_os_error()));
            }
            camera.buffers.push(Mapped { at, len });
            camera
                .device
                .ioctl(QBUF, &mut buf)
                .map_err(|e| busy("queueing a buffer", e))?;
        }
        let mut kind = Raw::<4>::new();
        kind.set_u32(0, CAPTURE);
        camera
            .device
            .ioctl(STREAMON, &mut kind)
            .map_err(|e| busy("starting", e))?;
        camera.opened = Instant::now();
        Ok(camera)
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn describe(&self) -> String {
        let name = String::from_utf8_lossy(&self.format.to_le_bytes()).into_owned();
        let (num, den) = self.frame_rate;
        let rate = if num > 0 {
            den as f32 / num as f32
        } else {
            0.0
        };
        format!("{name} {} × {} at {rate:.0}", self.width, self.height)
    }

    pub fn next(&mut self, timeout: Duration) -> Result<Option<Frame>, Error> {
        if !self.wait(timeout)? {
            return Ok(None);
        }
        let mut buf = self.dequeue()?;
        // Keep only the newest picture: if more are waiting (the tracker
        // is slower than the camera), hand the older ones straight back.
        while self.wait(Duration::ZERO)? {
            let newer = self.dequeue()?;
            self.queue(&mut buf)?;
            buf = newer;
        }
        let time = self.opened.elapsed().as_secs_f64();
        let index = buf.u32(0) as usize;
        let used = (buf.u32(8) as usize).min(self.buffers.get(index).map_or(0, |b| b.len));
        let frame = self.buffers.get(index).and_then(|mapped| {
            // SAFETY: the kernel filled `used` bytes of this mapped buffer
            // and won't touch it until it is queued again below.
            let bytes = unsafe { std::slice::from_raw_parts(mapped.at as *const u8, used) };
            self.picture(bytes)
        });
        self.queue(&mut buf)?;
        Ok(frame.map(|(width, height, rgb)| Frame {
            width,
            height,
            rgb,
            time,
        }))
    }

    fn picture(&self, bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        match self.format {
            MJPG => convert::mjpeg_to_rgb(bytes),
            _ => convert::yuyv_to_rgb(bytes, self.width, self.height)
                .map(|rgb| (self.width, self.height, rgb)),
        }
    }

    /// Whether a picture is ready within `timeout`.
    fn wait(&self, timeout: Duration) -> Result<bool, Error> {
        let mut poll = libc::pollfd {
            fd: self.device.0,
            events: libc::POLLIN,
            revents: 0,
        };
        let ms = timeout.as_millis().min(i32::MAX as u128) as libc::c_int;
        // SAFETY: one valid pollfd.
        let r = unsafe { libc::poll(&mut poll, 1, ms) };
        if r < 0 {
            let e = std::io::Error::last_os_error();
            if e.raw_os_error() == Some(libc::EINTR) {
                return Ok(false);
            }
            return Err(Error::Stopped(e.to_string()));
        }
        if poll.revents & (libc::POLLERR | libc::POLLHUP) != 0 {
            return Err(Error::Stopped("the camera was unplugged or stopped".into()));
        }
        Ok(r > 0 && poll.revents & libc::POLLIN != 0)
    }

    fn dequeue(&self) -> Result<Raw<BUFFER>, Error> {
        let mut buf = buffer(0);
        self.device
            .ioctl(DQBUF, &mut buf)
            .map_err(|e| Error::Stopped(e.to_string()))?;
        Ok(buf)
    }

    fn queue(&self, buf: &mut Raw<BUFFER>) -> Result<(), Error> {
        self.device
            .ioctl(QBUF, buf)
            .map_err(|e| Error::Stopped(e.to_string()))
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        let mut kind = Raw::<4>::new();
        kind.set_u32(0, CAPTURE);
        let _ = self.device.ioctl(STREAMOFF, &mut kind);
        for mapped in &self.buffers {
            // SAFETY: mapped in `open` with this length, unmapped once.
            unsafe { libc::munmap(mapped.at, mapped.len) };
        }
    }
}

/// A v4l2_buffer for capture into memory-mapped buffer `index`.
fn buffer(index: u32) -> Raw<BUFFER> {
    let mut buf = Raw::<BUFFER>::new();
    buf.set_u32(0, index);
    buf.set_u32(4, CAPTURE);
    buf.set_u32(60, MMAP);
    buf
}

/// The picture formats the device offers.
fn formats(device: &Device) -> Vec<u32> {
    (0..64)
        .map_while(|index| {
            let mut desc = Raw::<FMTDESC>::new();
            desc.set_u32(0, index);
            desc.set_u32(4, CAPTURE);
            device
                .ioctl(ENUM_FMT, &mut desc)
                .ok()
                .map(|()| desc.u32(44))
        })
        .collect()
}

/// The fixed picture sizes the device offers in `format`.
fn sizes(device: &Device, format: u32) -> Vec<(u32, u32)> {
    (0..256)
        .map_while(|index| {
            let mut size = Raw::<FRMSIZEENUM>::new();
            size.set_u32(0, index);
            size.set_u32(4, format);
            device.ioctl(ENUM_FRAMESIZES, &mut size).ok().map(|()| size)
        })
        .filter(|size| size.u32(8) == FRMSIZE_DISCRETE)
        .map(|size| (size.u32(12), size.u32(16)))
        .collect()
}

/// The offered size nearest the one asked for (by height, then width).
pub(crate) fn nearest_size(sizes: &[(u32, u32)], want: Request) -> Option<(u32, u32)> {
    sizes.iter().copied().min_by_key(|&(w, h)| {
        (
            (i64::from(h) - i64::from(want.height)).abs(),
            (i64::from(w) - i64::from(want.width)).abs(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The request numbers as `linux/videodev2.h` gives them on 64-bit
    /// systems (the structures' sizes are in them).
    #[test]
    fn the_request_numbers_match_the_kernel_header() {
        assert_eq!(QUERYCAP, 0x8068_5600);
        assert_eq!(ENUM_FMT, 0xc040_5602);
        assert_eq!(S_FMT, 0xc0d0_5605);
        assert_eq!(REQBUFS, 0xc014_5608);
        assert_eq!(QUERYBUF, 0xc058_5609);
        assert_eq!(QBUF, 0xc058_560f);
        assert_eq!(DQBUF, 0xc058_5611);
        assert_eq!(STREAMON, 0x4004_5612);
        assert_eq!(STREAMOFF, 0x4004_5613);
        assert_eq!(S_PARM, 0xc0cc_5616);
        assert_eq!(ENUM_FRAMESIZES, 0xc02c_564a);
        assert_eq!(MJPG, 0x4750_4a4d);
        assert_eq!(YUYV, 0x5659_5559);
    }

    #[test]
    fn the_nearest_offered_size_is_taken() {
        let offered = [(640, 480), (1280, 720), (1920, 1080), (960, 720)];
        let want = Request::default();
        assert_eq!(nearest_size(&offered, want), Some((1280, 720)));
        assert_eq!(nearest_size(&[(640, 480)], want), Some((640, 480)));
        assert_eq!(nearest_size(&[], want), None);
    }

    #[test]
    fn listing_cameras_without_any_finds_none_and_opening_one_says_so() {
        // The test machine may have no cameras at all; it mustn't fail.
        let _ = cameras();
        assert!(matches!(
            Camera::open("/dev/no-such-camera", Request::default()),
            Err(Error::NotFound(_))
        ));
    }
}
