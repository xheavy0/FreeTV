// No console window beside the program.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalogue;
mod disks;
mod guide;
mod health;
mod logos;
mod player;
mod shift;
mod surface;
mod vlc;

use catalogue::{Channel, Source};
use guide::{Guide, Programme, Wish};
use player::{Order, Shape};
use shift::Shift;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc::Sender};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};

struct App {
    http: reqwest::Client,
    cache: PathBuf,
    checks: health::Checks,
    guide: Guide,
    orders: OnceLock<Mutex<Sender<Order>>>,
    shift: Arc<Shift>,
    /// libVLC's version, or why there is no player.
    engine: Mutex<Option<Result<String, String>>>,
}

impl App {
    fn order(&self, order: Order) {
        if let Some(orders) = self.orders.get() {
            // The player's thread ends only when it did not start; the page knows then.
            let _ = orders.lock().unwrap().send(order);
        }
    }
}

/// The channels as they are on the disk, or from the network where there are none
/// yet or a new list is wanted.
#[tauri::command]
async fn channels(app: State<'_, App>, renew: bool) -> Result<tauri::ipc::Response, String> {
    // It is JSON already, some megabytes of it, and the page reads it as it is.
    if !renew && let Some(kept) = catalogue::kept(&app.cache) {
        return Ok(tauri::ipc::Response::new(kept));
    }
    catalogue::fetch(&app.http, &app.cache).await.map(tauri::ipc::Response::new)
}

#[tauri::command]
async fn playlist(app: State<'_, App>, url: String) -> Result<Vec<Channel>, String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("not a web address".into());
    }
    let answer = app.http.get(&url).timeout(Duration::from_secs(60)).send().await.and_then(|r| r.error_for_status()).map_err(|e| e.without_url().to_string())?;
    Ok(catalogue::playlist(&answer.text().await.map_err(|e| e.without_url().to_string())?))
}

#[tauri::command]
async fn check(app: State<'_, App>, source: Source) -> Result<health::Health, ()> {
    Ok(health::check(&app.checks, &app.http, &source).await)
}

/// What these channels show now, as far as it is known.
#[tauri::command]
async fn guide(app: State<'_, App>, wishes: Vec<Wish>) -> Result<HashMap<String, Programme>, ()> {
    Ok(app.guide.now(&app.http, &app.cache, &wishes).await)
}

#[tauri::command]
fn play(app: State<App>, token: u64, sources: Vec<Source>, first: usize, glance: bool) {
    app.order(Order::Play { token, sources, first, glance });
}
/// What plays behind the page is watched from now on.
#[tauri::command]
fn watch(app: State<App>) {
    app.order(Order::Watch);
}
#[tauri::command]
fn stop(app: State<App>) {
    app.order(Order::Stop);
}
#[tauri::command]
fn pause(app: State<App>, on: bool) {
    app.order(Order::Pause(on));
}
#[tauri::command]
fn volume(app: State<App>, percent: i32) {
    app.order(Order::Volume(percent));
}
#[tauri::command]
fn mute(app: State<App>, on: bool) {
    app.order(Order::Mute(on));
}
#[tauri::command]
fn shape(app: State<App>, shape: Shape) {
    app.order(Order::Shape(shape));
}
#[tauri::command]
fn audio_track(app: State<App>, id: i32) {
    app.order(Order::Audio(id));
}
#[tauri::command]
fn subtitle(app: State<App>, id: i32) {
    app.order(Order::Subtitle(id));
}
#[tauri::command]
fn seek(app: State<App>, second: u64) {
    app.order(Order::Seek(second));
}
#[tauri::command]
fn live(app: State<App>) {
    app.order(Order::Live);
}
/// The disks that can keep what is rewound.
#[tauri::command]
async fn disks(app: State<'_, App>) -> Result<Vec<disks::Disk>, ()> {
    Ok(disks::all(&app.cache))
}
/// Where it is kept from now on (disks.rs). Until the page says it, nothing is.
#[tauri::command]
fn keep(app: State<App>, place: String) -> Result<(), String> {
    let kept = match disks::folder(&app.cache, &place) {
        // Where nothing was chosen, the program's own folder is there for a disk that is not to be written to.
        Ok(folder) => app.shift.keep(folder).or_else(|e| if place.is_empty() { app.shift.keep(Some(shift::folder(&app.cache))) } else { Err(e) }).map_err(|e| e.to_string()),
        // Nothing goes to the old place when the new one is not there.
        Err(e) => app.shift.keep(None).map_err(|e| e.to_string()).and(Err(e)),
    };
    if kept != Ok(false) {
        app.order(Order::Again);
    }
    kept.map(drop)
}
/// Null while libVLC still starts.
#[tauri::command]
fn engine(app: State<App>) -> Option<Result<String, String>> {
    app.engine.lock().unwrap().clone()
}

/// Minimized, the page neither draws nor keeps what it can make again.
fn seen(window: &tauri::WebviewWindow, on: bool) {
    let _ = window.with_webview(move |view| {
        use webview2_com::Microsoft::Web::WebView2::Win32::{COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, ICoreWebView2_19};
        use windows_core::Interface;
        let controller = view.controller();
        // SAFETY: calls on the thread of the window, on the page that it has. An older
        // WebView2 does not know the second one.
        unsafe {
            let _ = controller.SetIsVisible(on);
            if let Ok(page) = controller.CoreWebView2().and_then(|p| p.cast::<ICoreWebView2_19>()) {
                let _ = page.SetMemoryUsageTargetLevel(if on { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW });
            }
        }
    });
}

fn begin(handle: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let window = handle.get_webview_window("main").ok_or("no window")?;
    let size = window.inner_size()?;
    let hwnd = surface::create(window.hwnd()?.0 as isize, size.width, size.height);
    // libVLC cannot open Windows' long form of a path (\\?\C:\…).
    let folder = handle.path().resource_dir()?.join("vlc");
    let folder = folder.to_string_lossy().strip_prefix(r"\\?\").map(PathBuf::from).unwrap_or(folder);
    let (say, ready) = (handle.clone(), handle.clone());
    let orders = player::start(
        folder,
        hwnd,
        handle.state::<App>().shift.clone(),
        move |status| drop(say.emit("player", status)),
        move |result| {
            *ready.state::<App>().engine.lock().unwrap() = Some(result.clone());
            let _ = ready.emit("engine", result);
        },
    );
    let app = handle.state::<App>();
    let _ = app.orders.set(Mutex::new(orders));
    app.order(Order::Window(size.width, size.height));
    Ok(())
}

/// The time is shared by all addresses of a server, so a dead one among four
/// is left after a second and a half.
fn http() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder().connect_timeout(Duration::from_secs(6)).build()
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .register_asynchronous_uri_scheme_protocol("logo", |context, request, responder| {
            let handle = context.app_handle().clone();
            let path = request.uri().path().trim_start_matches('/').to_string();
            tauri::async_runtime::spawn(async move {
                let url = percent_encoding::percent_decode_str(&path).decode_utf8_lossy().into_owned();
                let app = handle.state::<App>();
                responder.respond(logos::answer(&app.http, &app.cache, &url).await);
            });
        })
        .invoke_handler(tauri::generate_handler![channels, playlist, check, guide, play, watch, stop, pause, volume, mute, shape, audio_track, subtitle, seek, live, disks, keep, engine])
        .setup(|app| {
            let http = http()?;
            let cache = app.path().app_cache_dir()?;
            let shift = Arc::new(Shift::new(http.clone(), tauri::async_runtime::handle().inner().clone())?);
            // What an earlier run left, if it was ended the hard way.
            let _ = std::fs::remove_dir_all(shift::folder(&cache));
            app.manage(App { http, shift, cache, checks: Default::default(), guide: Guide::default(), orders: OnceLock::new(), engine: Mutex::default() });
            begin(app.handle())
        })
        .on_window_event(|window, event| {
            let WindowEvent::Resized(size) = event else { return };
            // Minimized, it can still say some size of its own.
            static SEEN: AtomicBool = AtomicBool::new(true);
            let on = size.width > 0 && !window.is_minimized().unwrap_or(false);
            let app = window.state::<App>();
            if SEEN.swap(on, Ordering::Relaxed) != on {
                app.order(Order::Seen(on));
                if let Some(page) = window.app_handle().get_webview_window("main") {
                    seen(&page, on);
                }
            }
            if on {
                surface::resize(size.width, size.height);
                app.order(Order::Window(size.width, size.height));
            }
        })
        .build(tauri::generate_context!())
        .expect("Free TV did not start")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<App>().shift.clean();
            }
        });
}
