//! Native full-screen MP4 (H.264) screen recording via Media Foundation + GDI.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, SYSTEMTIME};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Shell::{FOLDERID_Videos, SHGetKnownFolderPath, KF_FLAG_CREATE};
use windows::Win32::UI::WindowsAndMessaging::{
    DrawIconEx, GetCursorInfo, GetIconInfo, CURSORINFO, CURSOR_SHOWING, DI_NORMAL, ICONINFO,
};

const FPS: u32 = 30;
const BITRATE: u32 = 8_000_000;
const FRAME_DURATION_100NS: i64 = 10_000_000 / FPS as i64;

pub struct Recorder {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    path: PathBuf,
}

impl Recorder {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Signal the recorder to stop and finalize asynchronously so the UI never blocks.
    pub fn stop(mut self) {
        self.stop.store(true, Relaxed);
        self.handle.take();
    }

    /// Signal the recorder to stop and wait until the MP4 file is fully finalized.
    pub fn stop_and_wait(mut self) {
        self.stop.store(true, Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

fn pack_u64(hi: u32, lo: u32) -> u64 {
    ((hi as u64) << 32) | (lo as u64)
}

fn even_dims(w: i32, h: i32) -> (u32, u32) {
    ((w & !1).max(2) as u32, (h & !1).max(2) as u32)
}

fn format_filename(st: SYSTEMTIME) -> String {
    format!(
        "Recording {:04}-{:02}-{:02} {:02}-{:02}-{:02}.mp4",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
    )
}

fn output_path() -> Result<PathBuf, String> {
    let base = unsafe {
        match SHGetKnownFolderPath(&FOLDERID_Videos, KF_FLAG_CREATE, None) {
            Ok(pw) => {
                let s = pw.to_string().unwrap_or_default();
                CoTaskMemFree(Some(pw.0 as _));
                if s.is_empty() {
                    crate::util::data_dir().join("Recordings")
                } else {
                    PathBuf::from(s).join("Winbar")
                }
            }
            Err(_) => crate::util::data_dir().join("Recordings"),
        }
    };
    std::fs::create_dir_all(&base).map_err(|e| format!("Could not create recordings folder: {e}"))?;
    let st = unsafe { GetLocalTime() };
    Ok(base.join(format_filename(st)))
}

fn target_monitor(monitor: isize) -> Option<(i32, i32, u32, u32)> {
    let mons = crate::util::monitors();
    let m = mons
        .iter()
        .find(|m| m.id == monitor)
        .or_else(|| mons.iter().find(|m| m.primary))
        .or_else(|| mons.first())?;
    let (w, h) = even_dims(m.w, m.h);
    Some((m.x, m.y, w, h))
}

pub fn start(monitor: isize, on_done: impl FnOnce(Result<PathBuf, String>) + Send + 'static) -> Result<Recorder, String> {
    let (mx, my, w, h) = target_monitor(monitor).ok_or_else(|| "No monitor found".to_string())?;
    let path = output_path()?;
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);
    let out_path = path.clone();

    let handle = std::thread::Builder::new()
        .name("screen-record".into())
        .spawn(move || {
            let res = record_loop(mx, my, w, h, &out_path, &stop_flag).map(|()| out_path);
            on_done(res);
        })
        .map_err(|e| format!("Could not start recorder thread: {e}"))?;

    Ok(Recorder { stop, handle: Some(handle), path })
}

struct ComMfGuard;

impl ComMfGuard {
    fn init() -> Result<Self, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET).map_err(|e| format!("Media Foundation failed to start: {e}"))?;
        }
        Ok(Self)
    }
}

impl Drop for ComMfGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            CoUninitialize();
        }
    }
}

struct GdiCapture {
    screen_dc: HDC,
    mem_dc: HDC,
    dib: HBITMAP,
    old_obj: HGDIOBJ,
    bits: *mut u8,
    w: u32,
    h: u32,
}

impl GdiCapture {
    fn new(w: u32, h: u32) -> Result<Self, String> {
        unsafe {
            let screen_dc = GetDC(None);
            if screen_dc.is_invalid() {
                return Err("Could not acquire screen DC".into());
            }
            let mem_dc = CreateCompatibleDC(Some(screen_dc));
            if mem_dc.is_invalid() {
                ReleaseDC(None, screen_dc);
                return Err("Could not create compatible DC".into());
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w as i32,
                    // Negative height produces a top-down DIB matching positive MF_MT_DEFAULT_STRIDE.
                    biHeight: -(h as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let dib = match CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(b) if !b.is_invalid() && !bits.is_null() => b,
                _ => {
                    let _ = DeleteDC(mem_dc);
                    ReleaseDC(None, screen_dc);
                    return Err("Could not create capture bitmap".into());
                }
            };
            let old_obj = SelectObject(mem_dc, dib.into());
            Ok(Self { screen_dc, mem_dc, dib, old_obj, bits: bits as *mut u8, w, h })
        }
    }

    fn grab(&self, mx: i32, my: i32) {
        unsafe {
            let _ = BitBlt(self.mem_dc, 0, 0, self.w as i32, self.h as i32, Some(self.screen_dc), mx, my, SRCCOPY);
            let mut ci = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
            if GetCursorInfo(&mut ci).is_ok() && (ci.flags.0 & CURSOR_SHOWING.0 != 0) && !ci.hCursor.is_invalid() {
                let cx = ci.ptScreenPos.x - mx;
                let cy = ci.ptScreenPos.y - my;
                if cx >= -64 && cy >= -64 && cx < self.w as i32 + 64 && cy < self.h as i32 + 64 {
                    let mut ii = ICONINFO::default();
                    let hicon: windows::Win32::UI::WindowsAndMessaging::HICON = ci.hCursor.into();
                    if GetIconInfo(hicon, &mut ii).is_ok() {
                        let _ = DrawIconEx(
                            self.mem_dc,
                            cx - ii.xHotspot as i32,
                            cy - ii.yHotspot as i32,
                            hicon,
                            0,
                            0,
                            0,
                            None,
                            DI_NORMAL,
                        );
                        if !ii.hbmMask.is_invalid() {
                            let _ = DeleteObject(ii.hbmMask.into());
                        }
                        if !ii.hbmColor.is_invalid() {
                            let _ = DeleteObject(ii.hbmColor.into());
                        }
                    }
                }
            }
        }
    }
}

impl Drop for GdiCapture {
    fn drop(&mut self) {
        unsafe {
            let _ = SelectObject(self.mem_dc, self.old_obj);
            let _ = DeleteObject(self.dib.into());
            let _ = DeleteDC(self.mem_dc);
            ReleaseDC(None, self.screen_dc);
        }
    }
}

fn record_loop(mx: i32, my: i32, w: u32, h: u32, path: &Path, stop: &AtomicBool) -> Result<(), String> {
    let _mf = ComMfGuard::init()?;
    let cap = GdiCapture::new(w, h)?;
    let frame_bytes = (w as usize) * (h as usize) * 4;
    let url = HSTRING::from(path.as_os_str());

    let (writer, stream_idx) = unsafe {
        let mut attrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attrs, 1).map_err(|e| format!("MFCreateAttributes failed: {e}"))?;
        let attrs = attrs.ok_or_else(|| "MFCreateAttributes returned null".to_string())?;
        let _ = attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1);

        let writer = MFCreateSinkWriterFromURL(PCWSTR(url.as_ptr()), None, &attrs)
            .map_err(|e| format!("MFCreateSinkWriterFromURL failed: {e}"))?;

        let out_type = MFCreateMediaType().map_err(|e| format!("MFCreateMediaType (out) failed: {e}"))?;
        out_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(|e| e.to_string())?;
        out_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264).map_err(|e| e.to_string())?;
        out_type.SetUINT32(&MF_MT_AVG_BITRATE, BITRATE).map_err(|e| e.to_string())?;
        out_type.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).map_err(|e| e.to_string())?;
        out_type.SetUINT64(&MF_MT_FRAME_SIZE, pack_u64(w, h)).map_err(|e| e.to_string())?;
        out_type.SetUINT64(&MF_MT_FRAME_RATE, pack_u64(FPS, 1)).map_err(|e| e.to_string())?;
        out_type.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack_u64(1, 1)).map_err(|e| e.to_string())?;
        let stream_idx = writer.AddStream(&out_type).map_err(|e| format!("AddStream failed: {e}"))?;

        let in_type = MFCreateMediaType().map_err(|e| format!("MFCreateMediaType (in) failed: {e}"))?;
        in_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(|e| e.to_string())?;
        in_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).map_err(|e| e.to_string())?;
        in_type.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).map_err(|e| e.to_string())?;
        in_type.SetUINT64(&MF_MT_FRAME_SIZE, pack_u64(w, h)).map_err(|e| e.to_string())?;
        in_type.SetUINT64(&MF_MT_FRAME_RATE, pack_u64(FPS, 1)).map_err(|e| e.to_string())?;
        in_type.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack_u64(1, 1)).map_err(|e| e.to_string())?;
        in_type.SetUINT32(&MF_MT_DEFAULT_STRIDE, w * 4).map_err(|e| e.to_string())?;
        writer.SetInputMediaType(stream_idx, &in_type, None).map_err(|e| format!("SetInputMediaType failed: {e}"))?;

        writer.BeginWriting().map_err(|e| format!("BeginWriting failed: {e}"))?;
        (writer, stream_idx)
    };

    let t0 = Instant::now();
    let frame_step = Duration::from_nanos(1_000_000_000 / FPS as u64);
    let mut frame_index: u64 = 0;

    while !stop.load(Relaxed) {
        cap.grab(mx, my);
        let sample_time = (t0.elapsed().as_nanos() / 100) as i64;
        unsafe {
            let buffer = MFCreateMemoryBuffer(frame_bytes as u32).map_err(|e| format!("MFCreateMemoryBuffer failed: {e}"))?;
            let mut dst: *mut u8 = std::ptr::null_mut();
            buffer.Lock(&mut dst, None, None).map_err(|e| format!("Buffer lock failed: {e}"))?;
            std::ptr::copy_nonoverlapping(cap.bits, dst, frame_bytes);
            let _ = buffer.Unlock();
            buffer.SetCurrentLength(frame_bytes as u32).map_err(|e| format!("SetCurrentLength failed: {e}"))?;

            let sample = MFCreateSample().map_err(|e| format!("MFCreateSample failed: {e}"))?;
            sample.AddBuffer(&buffer).map_err(|e| format!("AddBuffer failed: {e}"))?;
            sample.SetSampleTime(sample_time).map_err(|e| format!("SetSampleTime failed: {e}"))?;
            sample.SetSampleDuration(FRAME_DURATION_100NS).map_err(|e| format!("SetSampleDuration failed: {e}"))?;
            writer.WriteSample(stream_idx, &sample).map_err(|e| format!("WriteSample failed: {e}"))?;
        }

        frame_index += 1;
        let deadline = t0 + frame_step.saturating_mul(frame_index as u32);
        while !stop.load(Relaxed) {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            std::thread::sleep((deadline - now).min(Duration::from_millis(5)));
        }
    }

    let _ = CloseHandle;
    unsafe {
        writer.Finalize().map_err(|e| format!("Finalize failed: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn even_dimensions_round_down_safely() {
        assert_eq!(even_dims(1920, 1080), (1920, 1080));
        assert_eq!(even_dims(1921, 1081), (1920, 1080));
        assert_eq!(even_dims(0, 1), (2, 2));
        assert_eq!(even_dims(-10, 3), (2, 2));
    }

    #[test]
    fn output_filename_is_sortable_mp4() {
        let st = SYSTEMTIME { wYear: 2026, wMonth: 12, wDay: 30, wHour: 9, wMinute: 5, wSecond: 7, ..Default::default() };
        assert_eq!(format_filename(st), "Recording 2026-12-30 09-05-07.mp4");
    }
}
