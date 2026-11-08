//! The Media Foundation decoder: the movie's plain bytes go in through a
//! read-only `IStream` over the [`Source`], a source reader decodes the
//! H.264 pictures to RGB32 and the AAC sound to 16-bit stereo PCM at the
//! mixer's rate (the reader inserts the converters).
#![allow(unsafe_code)]

use crate::{Format, Frame, RATE, Shared, Source};
use std::{
    io,
    sync::{Arc, Mutex, mpsc::Sender},
};
use windows::{
    Win32::{
        Foundation::{E_NOTIMPL, S_FALSE, S_OK, STG_E_INVALIDFUNCTION},
        Media::MediaFoundation::*,
        System::Com::{
            COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize, ISequentialStream_Impl, IStream,
            IStream_Impl, LOCKTYPE, STATFLAG, STATSTG, STGC, STREAM_SEEK, STREAM_SEEK_CUR,
            STREAM_SEEK_END, STREAM_SEEK_SET,
        },
    },
    core::{HRESULT, Ref, implement, w},
};

/// A read-only COM stream over the movie's plain bytes.
#[implement(IStream)]
struct PlainStream {
    source: Arc<Mutex<Box<dyn Source>>>,
    position: Mutex<u64>,
    len: u64,
}

impl ISequentialStream_Impl for PlainStream_Impl {
    fn Read(&self, pv: *mut core::ffi::c_void, cb: u32, pcbread: *mut u32) -> HRESULT {
        let (Ok(mut source), Ok(mut position)) = (self.source.lock(), self.position.lock()) else {
            return STG_E_INVALIDFUNCTION;
        };
        let want = (cb as u64).min(self.len.saturating_sub(*position)) as usize;
        // SAFETY: the caller hands a buffer of `cb` bytes.
        let buf = unsafe { std::slice::from_raw_parts_mut(pv.cast::<u8>(), want) };
        let mut done = 0;
        while done < want {
            match source.read_at(*position + done as u64, &mut buf[done..]) {
                Ok(0) => break,
                Ok(n) => done += n,
                Err(_) => return STG_E_INVALIDFUNCTION,
            }
        }
        *position += done as u64;
        if !pcbread.is_null() {
            // SAFETY: a non-null out pointer from the caller.
            unsafe { *pcbread = done as u32 };
        }
        if done < cb as usize { S_FALSE } else { S_OK }
    }

    fn Write(&self, _pv: *const core::ffi::c_void, _cb: u32, _pcbwritten: *mut u32) -> HRESULT {
        STG_E_INVALIDFUNCTION
    }
}

impl IStream_Impl for PlainStream_Impl {
    fn Seek(
        &self,
        dlibmove: i64,
        dworigin: STREAM_SEEK,
        plibnewposition: *mut u64,
    ) -> windows::core::Result<()> {
        let mut position = self
            .position
            .lock()
            .map_err(|_| windows::core::Error::from(STG_E_INVALIDFUNCTION))?;
        let base = match dworigin {
            STREAM_SEEK_SET => 0,
            STREAM_SEEK_CUR => *position as i64,
            STREAM_SEEK_END => self.len as i64,
            _ => return Err(STG_E_INVALIDFUNCTION.into()),
        };
        let to = base
            .checked_add(dlibmove)
            .filter(|&p| p >= 0)
            .ok_or(windows::core::Error::from(STG_E_INVALIDFUNCTION))?;
        *position = to as u64;
        if !plibnewposition.is_null() {
            // SAFETY: a non-null out pointer from the caller.
            unsafe { *plibnewposition = to as u64 };
        }
        Ok(())
    }

    fn SetSize(&self, _libnewsize: u64) -> windows::core::Result<()> {
        Err(STG_E_INVALIDFUNCTION.into())
    }

    fn CopyTo(
        &self,
        _pstm: Ref<IStream>,
        _cb: u64,
        _pcbread: *mut u64,
        _pcbwritten: *mut u64,
    ) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn Commit(&self, _grfcommitflags: &STGC) -> windows::core::Result<()> {
        Ok(())
    }

    fn Revert(&self) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn LockRegion(
        &self,
        _liboffset: u64,
        _cb: u64,
        _dwlocktype: &LOCKTYPE,
    ) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn UnlockRegion(
        &self,
        _liboffset: u64,
        _cb: u64,
        _dwlocktype: u32,
    ) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn Stat(&self, pstatstg: *mut STATSTG, _grfstatflag: &STATFLAG) -> windows::core::Result<()> {
        if pstatstg.is_null() {
            return Err(STG_E_INVALIDFUNCTION.into());
        }
        // SAFETY: a non-null out pointer from the caller; STATSTG is plain
        // data and an all-zero value is valid (a null name).
        unsafe {
            *pstatstg = STATSTG {
                r#type: 2, // STGTY_STREAM
                cbSize: self.len,
                ..Default::default()
            };
        }
        Ok(())
    }

    fn Clone(&self) -> windows::core::Result<IStream> {
        let position = *self
            .position
            .lock()
            .map_err(|_| windows::core::Error::from(STG_E_INVALIDFUNCTION))?;
        Ok(PlainStream {
            source: self.source.clone(),
            position: Mutex::new(position),
            len: self.len,
        }
        .into())
    }
}

fn other(e: windows::core::Error) -> io::Error {
    io::Error::other(format!("Media Foundation: {e}"))
}

const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
const AUDIO: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;

/// Opens the reader and sets its outputs; the picture format.
unsafe fn open(
    source: Box<dyn Source>,
) -> windows::core::Result<(IMFSourceReader, Format, bool, i32)> {
    let len = source.len();
    let stream: IStream = PlainStream {
        source: Arc::new(Mutex::new(source)),
        position: Mutex::new(0),
        len,
    }
    .into();
    // SAFETY (whole block): Media Foundation calls on live interfaces from
    // this thread, which entered the multithreaded apartment.
    unsafe {
        let bytes = MFCreateMFByteStreamOnStream(&stream)?;
        if let Ok(attributes) = windows::core::Interface::cast::<IMFAttributes>(&bytes) {
            attributes.SetString(&MF_BYTESTREAM_CONTENT_TYPE, w!("video/mp4"))?;
        }
        let mut attributes = None;
        MFCreateAttributes(&mut attributes, 2)?;
        let attributes = attributes.ok_or(windows::core::Error::from(E_NOTIMPL))?;
        attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
        let reader = MFCreateSourceReaderFromByteStream(&bytes, &attributes)?;
        let video = MFCreateMediaType()?;
        video.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        video.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
        reader.SetCurrentMediaType(VIDEO, None, &video)?;
        let sound = MFCreateMediaType()?;
        sound.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        sound.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
        sound.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
        sound.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE)?;
        sound.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        sound.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
        sound.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE * 4)?;
        let has_sound = reader.SetCurrentMediaType(AUDIO, None, &sound).is_ok();
        if !has_sound {
            let _ = reader.SetStreamSelection(AUDIO, false);
        }
        let current = reader.GetCurrentMediaType(VIDEO)?;
        let size = current.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let (width, height) = ((size >> 32) as u32, size as u32);
        let rate = current.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(30 << 32 | 1);
        let fps = (rate >> 32) as f64 / (rate as u32).max(1) as f64;
        let stride = current
            .GetUINT32(&MF_MT_DEFAULT_STRIDE)
            .map_or(width as i32 * 4, |s| s as i32);
        Ok((reader, Format { width, height, fps }, has_sound, stride))
    }
}

/// Copies an RGB32 buffer into top-down BGRA with opaque alpha.
fn picture(data: &[u8], width: u32, height: u32, stride: i32) -> Vec<u8> {
    let row = width as usize * 4;
    let mut out = vec![0u8; row * height as usize];
    let pitch = stride.unsigned_abs() as usize;
    for y in 0..height as usize {
        let src_row = if stride < 0 {
            height as usize - 1 - y
        } else {
            y
        };
        let Some(src) = data.get(src_row * pitch..src_row * pitch + row) else {
            break;
        };
        let dst = &mut out[y * row..(y + 1) * row];
        dst.copy_from_slice(src);
        for px in dst.as_chunks_mut::<4>().0 {
            px[3] = 255;
        }
    }
    out
}

/// Copies a sample's bytes out of its buffer.
unsafe fn bytes_of(sample: &IMFSample) -> windows::core::Result<Vec<u8>> {
    // SAFETY: the buffer is locked for the copy and unlocked after it.
    unsafe {
        let buffer = sample.ConvertToContiguousBuffer()?;
        let mut data = std::ptr::null_mut();
        let mut len = 0u32;
        buffer.Lock(&mut data, None, Some(&mut len))?;
        let out = std::slice::from_raw_parts(data, len as usize).to_vec();
        buffer.Unlock()?;
        Ok(out)
    }
}

pub(crate) fn run(
    source: Box<dyn Source>,
    shared: Arc<Shared>,
    format: Sender<io::Result<Format>>,
) {
    // SAFETY: COM and Media Foundation start and stop on this thread.
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let started = unsafe { MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET) };
    let result = started.and_then(|()| unsafe { open(source) });
    let (reader, f, has_sound, stride) = match result {
        Ok(v) => v,
        Err(e) => {
            shared.end(Some(e.to_string()));
            let _ = format.send(Err(other(e)));
            // SAFETY: balanced with the calls above.
            unsafe {
                let _ = MFShutdown();
                if com.is_ok() {
                    CoUninitialize();
                }
            }
            return;
        }
    };
    shared
        .has_sound
        .store(has_sound, std::sync::atomic::Ordering::Relaxed);
    let _ = format.send(Ok(f));
    let mut error = None;
    let mut ended = [false, !has_sound];
    while !shared.stopped() && !(ended[0] && ended[1]) {
        let (mut index, mut flags, mut time) = (0u32, 0u32, 0i64);
        let mut sample = None;
        // SAFETY: a blocking read with out pointers to locals.
        let read = unsafe {
            reader.ReadSample(
                MF_SOURCE_READER_ANY_STREAM.0 as u32,
                0,
                Some(&mut index),
                Some(&mut flags),
                Some(&mut time),
                Some(&mut sample),
            )
        };
        if let Err(e) = read {
            // After the last picture the reader can fail instead of
            // reporting the sound's end; that is the end, not an error.
            if !ended[0] {
                error = Some(e.to_string());
            }
            break;
        }
        // Stream 0 is the video, 1 the sound, in the order the reader sees
        // them [MP4 layout of the installed movies: video track first].
        let is_video = unsafe {
            reader
                .GetCurrentMediaType(index)
                .and_then(|t| t.GetGUID(&MF_MT_MAJOR_TYPE))
                .is_ok_and(|g| g == MFMediaType_Video)
        };
        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
            ended[usize::from(!is_video)] = true;
            // SAFETY: a call on the live reader.
            let _ = unsafe { reader.SetStreamSelection(index, false) };
            if is_video && has_sound {
                // The sound keeps going after the last picture.
                continue;
            }
        }
        let Some(sample) = sample else {
            continue;
        };
        let Ok(data) = (unsafe { bytes_of(&sample) }) else {
            continue;
        };
        if is_video {
            let frame = Frame {
                time: time as f64 / 1e7,
                bgra: picture(&data, f.width, f.height, stride),
            };
            if !shared.push_picture(frame) {
                break;
            }
        } else {
            let samples: Vec<i16> = data
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| i16::from_le_bytes(*b))
                .collect();
            shared.push_sound(&samples);
        }
    }
    drop(reader);
    shared.end(error);
    // SAFETY: balanced with the start-up calls.
    unsafe {
        let _ = MFShutdown();
        if com.is_ok() {
            CoUninitialize();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::picture;

    #[test]
    fn bottom_up_pictures_are_turned_over() {
        // Two rows of one pixel, stored bottom row first.
        let data = [1, 2, 3, 0, 4, 5, 6, 0];
        assert_eq!(picture(&data, 1, 2, -4), vec![4, 5, 6, 255, 1, 2, 3, 255]);
        assert_eq!(picture(&data, 1, 2, 4), vec![1, 2, 3, 255, 4, 5, 6, 255]);
    }
}
