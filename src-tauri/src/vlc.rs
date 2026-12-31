//! The part of libVLC's C interface that the player uses, loaded from the `vlc`
//! folder beside the program. The signatures are those of its 3.0 headers.

use libloading::Library;
use std::ffi::{CStr, CString, c_char, c_int, c_uint, c_void};
use std::path::Path;

type Ptr = *mut c_void;

#[repr(C)]
struct RawTrack {
    id: c_int,
    name: *mut c_char,
    next: *mut RawTrack,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Idle,
    Opening,
    Playing,
    Paused,
    /// It stopped by itself: the stream ended or broke.
    Over,
}

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize)]
pub struct Track {
    pub id: i32,
    pub name: String,
}

macro_rules! api {
    ($($name:ident: $sig:ty = $symbol:literal;)*) => {
        struct Api { $($name: $sig,)* _lib: Library }
        impl Api {
            unsafe fn load(lib: Library) -> Result<Self, libloading::Error> {
                // SAFETY: the types are those of the headers of this version of libVLC,
                // and the library stays loaded as long as the pointers.
                unsafe { Ok(Self { $($name: *lib.get::<$sig>($symbol)?,)* _lib: lib }) }
            }
        }
    };
}

api! {
    new: unsafe extern "C" fn(c_int, *const *const c_char) -> Ptr = b"libvlc_new\0";
    release: unsafe extern "C" fn(Ptr) = b"libvlc_release\0";
    version: unsafe extern "C" fn() -> *const c_char = b"libvlc_get_version\0";
    media_new: unsafe extern "C" fn(Ptr, *const c_char) -> Ptr = b"libvlc_media_new_location\0";
    media_option: unsafe extern "C" fn(Ptr, *const c_char) = b"libvlc_media_add_option\0";
    media_release: unsafe extern "C" fn(Ptr) = b"libvlc_media_release\0";
    player_new: unsafe extern "C" fn(Ptr) -> Ptr = b"libvlc_media_player_new\0";
    player_release: unsafe extern "C" fn(Ptr) = b"libvlc_media_player_release\0";
    set_media: unsafe extern "C" fn(Ptr, Ptr) = b"libvlc_media_player_set_media\0";
    set_hwnd: unsafe extern "C" fn(Ptr, Ptr) = b"libvlc_media_player_set_hwnd\0";
    play: unsafe extern "C" fn(Ptr) -> c_int = b"libvlc_media_player_play\0";
    pause: unsafe extern "C" fn(Ptr, c_int) = b"libvlc_media_player_set_pause\0";
    stop: unsafe extern "C" fn(Ptr) = b"libvlc_media_player_stop\0";
    state: unsafe extern "C" fn(Ptr) -> c_int = b"libvlc_media_player_get_state\0";
    time: unsafe extern "C" fn(Ptr) -> i64 = b"libvlc_media_player_get_time\0";
    has_vout: unsafe extern "C" fn(Ptr) -> c_uint = b"libvlc_media_player_has_vout\0";
    video_size: unsafe extern "C" fn(Ptr, c_uint, *mut c_uint, *mut c_uint) -> c_int = b"libvlc_video_get_size\0";
    mouse: unsafe extern "C" fn(Ptr, c_uint) = b"libvlc_video_set_mouse_input\0";
    keys: unsafe extern "C" fn(Ptr, c_uint) = b"libvlc_video_set_key_input\0";
    crop: unsafe extern "C" fn(Ptr, *const c_char) = b"libvlc_video_set_crop_geometry\0";
    aspect: unsafe extern "C" fn(Ptr, *const c_char) = b"libvlc_video_set_aspect_ratio\0";
    volume: unsafe extern "C" fn(Ptr, c_int) -> c_int = b"libvlc_audio_set_volume\0";
    mute: unsafe extern "C" fn(Ptr, c_int) = b"libvlc_audio_set_mute\0";
    video_track: unsafe extern "C" fn(Ptr) -> c_int = b"libvlc_video_get_track\0";
    set_video_track: unsafe extern "C" fn(Ptr, c_int) -> c_int = b"libvlc_video_set_track\0";
    audio_tracks: unsafe extern "C" fn(Ptr) -> *mut RawTrack = b"libvlc_audio_get_track_description\0";
    audio_track: unsafe extern "C" fn(Ptr) -> c_int = b"libvlc_audio_get_track\0";
    set_audio_track: unsafe extern "C" fn(Ptr, c_int) -> c_int = b"libvlc_audio_set_track\0";
    subtitles: unsafe extern "C" fn(Ptr) -> *mut RawTrack = b"libvlc_video_get_spu_description\0";
    subtitle: unsafe extern "C" fn(Ptr) -> c_int = b"libvlc_video_get_spu\0";
    set_subtitle: unsafe extern "C" fn(Ptr, c_int) -> c_int = b"libvlc_video_set_spu\0";
    tracks_release: unsafe extern "C" fn(*mut RawTrack) = b"libvlc_track_description_list_release\0";
}

/// libVLC with its one player. All of it stays on the thread that made it:
/// some calls wait for libVLC's own threads.
pub struct Vlc {
    api: Api,
    instance: Ptr,
    player: Ptr,
}

/// Text for C. What came from outside may hold a zero byte, which ends it there.
fn c(text: &str) -> CString {
    CString::new(text.split('\0').next().unwrap_or_default()).unwrap_or_default()
}

impl Vlc {
    pub fn open(folder: &Path, hwnd: isize) -> Result<Self, String> {
        let dll = folder.join("libvlc.dll");
        // SAFETY: it is the library that comes with the program. The flag makes
        // Windows look for libvlccore.dll beside it and not beside the program.
        let api = unsafe {
            use libloading::os::windows::{LOAD_WITH_ALTERED_SEARCH_PATH, Library as WinLibrary};
            let lib = WinLibrary::load_with_flags(&dll, LOAD_WITH_ALTERED_SEARCH_PATH).map_err(|e| format!("{}: {e}", dll.display()))?;
            Api::load(lib.into()).map_err(|e| e.to_string())?
        };
        let args = ["--quiet", "--no-video-title-show", "--no-osd", "--no-stats", "--network-caching=1500", "--http-reconnect"].map(c);
        let argv: Vec<_> = args.iter().map(|a| a.as_ptr()).collect();
        // SAFETY: the arguments live through the call, and both results are checked.
        unsafe {
            let instance = (api.new)(argv.len() as c_int, argv.as_ptr());
            if instance.is_null() {
                return Err("libVLC did not start".into());
            }
            let player = (api.player_new)(instance);
            if player.is_null() {
                (api.release)(instance);
                return Err("libVLC made no player".into());
            }
            (api.set_hwnd)(player, hwnd as Ptr);
            // The page over the video takes the mouse and the keys.
            (api.mouse)(player, 0);
            (api.keys)(player, 0);
            Ok(Self { api, instance, player })
        }
    }

    pub fn version(&self) -> String {
        // SAFETY: a static text of the library.
        unsafe { CStr::from_ptr((self.api.version)()) }.to_string_lossy().into_owned()
    }

    pub fn play(&self, url: &str, options: &[String]) -> bool {
        // SAFETY: the player holds its own reference to the media.
        unsafe {
            let media = (self.api.media_new)(self.instance, c(url).as_ptr());
            if media.is_null() {
                return false;
            }
            for option in options {
                (self.api.media_option)(media, c(option).as_ptr());
            }
            (self.api.set_media)(self.player, media);
            (self.api.media_release)(media);
            (self.api.play)(self.player) == 0
        }
    }

    pub fn stop(&self) {
        // SAFETY: here and below, the player lives as long as `self`.
        unsafe { (self.api.stop)(self.player) }
    }
    pub fn pause(&self, on: bool) {
        unsafe { (self.api.pause)(self.player, on.into()) }
    }
    pub fn state(&self) -> State {
        match unsafe { (self.api.state)(self.player) } {
            1 | 2 => State::Opening,
            3 => State::Playing,
            4 => State::Paused,
            6 | 7 => State::Over,
            _ => State::Idle,
        }
    }
    pub fn time(&self) -> i64 {
        unsafe { (self.api.time)(self.player) }
    }
    pub fn has_picture(&self) -> bool {
        unsafe { (self.api.has_vout)(self.player) > 0 }
    }
    pub fn size(&self) -> (u32, u32) {
        let (mut w, mut h) = (0, 0);
        unsafe { (self.api.video_size)(self.player, 0, &mut w, &mut h) };
        (w, h)
    }
    /// Cuts the picture to this shape ("16:9"), or shows all of it.
    pub fn crop(&self, shape: Option<&str>) {
        let shape = shape.map(c);
        unsafe { (self.api.crop)(self.player, shape.as_ref().map_or(std::ptr::null(), |s| s.as_ptr())) }
    }
    /// Stretches the picture to this shape, or keeps its own.
    pub fn aspect(&self, shape: Option<&str>) {
        let shape = shape.map(c);
        unsafe { (self.api.aspect)(self.player, shape.as_ref().map_or(std::ptr::null(), |s| s.as_ptr())) }
    }
    pub fn volume(&self, percent: i32) {
        unsafe { (self.api.volume)(self.player, percent.clamp(0, 100)) };
    }
    pub fn mute(&self, on: bool) {
        unsafe { (self.api.mute)(self.player, on.into()) }
    }

    /// −1 where there is none, or where it is off.
    pub fn video_track(&self) -> i32 {
        unsafe { (self.api.video_track)(self.player) }
    }
    /// With −1 nothing of the picture is decoded any more, and the sound goes on.
    pub fn set_video_track(&self, id: i32) {
        unsafe { (self.api.set_video_track)(self.player, id) };
    }

    fn list(&self, first: *mut RawTrack) -> Vec<Track> {
        let (mut tracks, mut at) = (Vec::new(), first);
        // SAFETY: a list that libVLC made for this call; it is freed once, after reading.
        unsafe {
            while let Some(track) = at.as_ref() {
                // −1 is "off", which the interface has words of its own for.
                if track.id >= 0 && !track.name.is_null() {
                    tracks.push(Track { id: track.id, name: CStr::from_ptr(track.name).to_string_lossy().into_owned() });
                }
                at = track.next;
            }
            if !first.is_null() {
                (self.api.tracks_release)(first);
            }
        }
        tracks
    }
    pub fn audio_tracks(&self) -> Vec<Track> {
        self.list(unsafe { (self.api.audio_tracks)(self.player) })
    }
    pub fn audio_track(&self) -> i32 {
        unsafe { (self.api.audio_track)(self.player) }
    }
    pub fn set_audio_track(&self, id: i32) {
        unsafe { (self.api.set_audio_track)(self.player, id) };
    }
    pub fn subtitles(&self) -> Vec<Track> {
        self.list(unsafe { (self.api.subtitles)(self.player) })
    }
    pub fn subtitle(&self) -> i32 {
        unsafe { (self.api.subtitle)(self.player) }
    }
    pub fn set_subtitle(&self, id: i32) {
        unsafe { (self.api.set_subtitle)(self.player, id) };
    }
}

impl Drop for Vlc {
    fn drop(&mut self) {
        // SAFETY: both were made in `open` and are released once.
        unsafe {
            (self.api.stop)(self.player);
            (self.api.player_release)(self.player);
            (self.api.release)(self.instance);
        }
    }
}
