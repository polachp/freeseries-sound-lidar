//! Voice effects for games: whether one is on, and everything that keeps it from being forgotten.
//! It lives here and not in the UI, so it holds with the window hidden or its page gone. Nothing is
//! saved: after a start every effect is off.
//!
//! While one is on, Windows is asked four times a second who records from the virtual microphone. An
//! app the user hasn't allowed (a meeting) turns it off; so does not being able to tell.

use freeseries::mic::Recorder;
use freeseries::voicefx::VoiceEffect;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

const TAG: &str = "tag";
/// Logical. Wide enough for the longest name, "Walkie-talkie voice on", with its button.
const TAG_SIZE: (f64, f64) = (330.0, 48.0);
const LOOK: Duration = Duration::from_millis(250);
/// How long the tag says why the effect went off.
const SAY_OFF: Duration = Duration::from_secs(5);

/// Why an effect is off although the user wanted it.
#[derive(Clone, PartialEq, Debug, serde::Serialize)]
pub struct Stopped {
    effect: VoiceEffect,
    /// It was on until the app came. False: the app was there first, so it never went on.
    was_on: bool,
    /// None: Windows didn't say who is listening.
    by: Option<Recorder>,
}

#[derive(Clone, Default, PartialEq, Debug, serde::Serialize)]
pub struct VoiceState {
    on: Option<VoiceEffect>,
    stopped: Option<Stopped>,
}

#[derive(Default)]
struct Inner {
    state: VoiceState,
    /// Executables' file names in lower case.
    allowed: Vec<String>,
    /// Bumped by every change, so a watch from before it ends.
    generation: u64,
}

#[derive(Default)]
pub struct Voice(Mutex<Inner>);

impl Voice {
    pub fn on(&self) -> Option<VoiceEffect> {
        self.0.lock().unwrap().state.on
    }
}

/// `Some` when the effect must be off: the first app nobody allowed, or `None` in it when nobody knows who is there.
fn blocker(recorders: Result<Vec<Recorder>, String>, allowed: &[String]) -> Option<Option<Recorder>> {
    match recorders {
        Ok(all) => all.into_iter().find(|r| !r.exe.as_ref().is_some_and(|exe| allowed.contains(exe))).map(Some),
        Err(e) => {
            log::warn!("voice effect: can't tell who uses the microphone: {e}");
            Some(None)
        }
    }
}

/// Who is on the virtual microphone and not allowed. Nobody can hear an effect while the mic is off.
fn blocked(app: &AppHandle) -> Option<Option<Recorder>> {
    let into = app.state::<crate::Mic>().cable()?;
    let allowed = app.state::<Voice>().0.lock().unwrap().allowed.clone();
    blocker(freeseries::mic::recorders(&into), &allowed)
}

#[tauri::command]
pub fn voice_state(app: AppHandle) -> VoiceState {
    app.state::<Voice>().0.lock().unwrap().state.clone()
}

#[tauri::command]
pub fn set_voice_allowed(app: AppHandle, apps: Vec<String>) {
    app.state::<Voice>().0.lock().unwrap().allowed = apps.into_iter().map(|a| a.to_lowercase()).collect();
}

/// Turns an effect on, or off with none. An app that may not hear it keeps it off; the state says which.
#[tauri::command(async)]
pub fn set_voice_effect(app: AppHandle, effect: Option<VoiceEffect>) {
    let Some(effect) = effect else { return change(&app, None, VoiceState::default()) };
    match blocked(&app) {
        Some(by) => stop(&app, None, effect, by),
        None => change(&app, None, VoiceState { on: Some(effect), stopped: None }),
    }
}

fn stop(app: &AppHandle, only: Option<u64>, effect: VoiceEffect, by: Option<Recorder>) {
    let was_on = app.state::<Voice>().on().is_some();
    change(app, only, VoiceState { on: None, stopped: Some(Stopped { effect, was_on, by }) });
}

/// The one place the state changes, so the sound, the tray icon, the tag and the UI never disagree.
/// `only`: not if something else changed it since.
fn change(app: &AppHandle, only: Option<u64>, state: VoiceState) {
    let voice = app.state::<Voice>();
    let (generation, was) = {
        let mut inner = voice.0.lock().unwrap();
        if only.is_some_and(|g| g != inner.generation) {
            return;
        }
        inner.generation += 1;
        app.state::<crate::Mic>().set_effect(state.on); // first, and under the lock: the voice is what matters
        (inner.generation, std::mem::replace(&mut inner.state, state.clone()))
    };
    log::info!("voice effect: {}", state.on.map_or("off", VoiceEffect::label));
    let _ = app.emit("voice-effect", ()); // only that it changed: two at once could arrive the wrong way round
    if let (Some(_), Some(Stopped { by, .. })) = (was.on, &state.stopped) {
        use tauri_plugin_notification::NotificationExt;
        let text = by.as_ref().map_or("Windows didn't say who uses your mic.".to_string(), |r| format!("{} opened your mic.", r.name));
        log::info!("voice effect turned off: {text}");
        let _ = app.notification().builder().title("Voice effect turned off").body(format!("{text} You sound like yourself.")).show();
    }
    let app = app.clone();
    std::thread::spawn(move || {
        show(&app, generation);
        if state.on.is_none() {
            std::thread::sleep(SAY_OFF);
            return show(&app, u64::MAX);
        }
        loop {
            std::thread::sleep(LOOK);
            if app.state::<Voice>().0.lock().unwrap().generation != generation {
                return;
            }
            if let (Some(by), Some(effect)) = (blocked(&app), state.on) {
                return stop(&app, Some(generation), effect, by);
            }
        }
    });
}

/// The tray icon in amber and the tag over the other windows while an effect is on, neither when none is. A tag whose effect went off
/// by itself stays until `SAY_OFF` is over: `generation` is the change it belongs to, a later one has its own say.
fn show(app: &AppHandle, generation: u64) {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _guard = ONE_AT_A_TIME.lock().unwrap();
    let (state, now) = {
        let inner = app.state::<Voice>();
        let inner = inner.0.lock().unwrap();
        (inner.state.clone(), inner.generation)
    };
    if let Some(tray) = app.tray_by_id(crate::TRAY) {
        let _ = tray.set_icon(if state.on.is_some() { Some(tauri::include_image!("icons/voice-effect.png")) } else { app.default_window_icon().cloned() });
    }
    let open = app.get_webview_window(TAG);
    let telling = generation == now && state.stopped.is_some();
    match open {
        Some(tag) if state.on.is_none() && !telling => {
            let _ = tag.destroy();
        }
        None if state.on.is_some() => {
            if let Err(e) = build_tag(app) {
                log::warn!("voice effect tag: {e}");
            }
        }
        _ => {}
    }
}

/// At the top of the main screen. It never takes the keyboard from the game, a click on it included.
/// Not from the main thread: building a webview there deadlocks on Windows.
fn build_tag(app: &AppHandle) -> tauri::Result<()> {
    let args = app.config().app.windows.first().and_then(|w| w.additional_browser_args.clone()).unwrap_or_default();
    let (x, y) = app.primary_monitor()?.map_or((0.0, 0.0), |m| {
        let (area, scale) = (m.work_area(), m.scale_factor());
        ((area.position.x as f64 + area.size.width as f64 / 2.0) / scale - TAG_SIZE.0 / 2.0, area.position.y as f64 / scale + 12.0)
    });
    WebviewWindowBuilder::new(app, TAG, WebviewUrl::App("index.html?tag".into()))
        .title("EarShotMixer voice effect")
        .inner_size(TAG_SIZE.0, TAG_SIZE.1)
        .position(x, y)
        .decorations(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(false)
        .focusable(false)
        .theme(Some(tauri::Theme::Dark))
        .background_color(tauri::window::Color(0xff, 0xb0, 0x20, 0xff))
        .additional_browser_args(&args)
        .build()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_allowed_apps_may_hear_an_effect() {
        let app = |exe: Option<&str>| Recorder { name: "x".into(), exe: exe.map(str::to_string) };
        let allowed = ["discord.exe".to_string(), "cs2.exe".to_string()];
        assert_eq!(blocker(Ok(vec![]), &allowed), None, "nobody listens");
        assert_eq!(blocker(Ok(vec![app(Some("discord.exe")), app(Some("cs2.exe"))]), &allowed), None);
        let teams = app(Some("ms-teams.exe"));
        assert_eq!(blocker(Ok(vec![app(Some("discord.exe")), teams.clone()]), &allowed), Some(Some(teams)), "beside an allowed one too");
        assert_eq!(blocker(Ok(vec![app(None)]), &allowed), Some(Some(app(None))), "one Windows won't name");
        assert_eq!(blocker(Err("gone".into()), &allowed), Some(None), "not knowing counts as no");
        assert!(Voice::default().on().is_none(), "off after a start");
    }

    /// What `voice.ts` expects.
    #[test]
    fn the_state_as_the_ui_reads_it() {
        let state = VoiceState { on: None, stopped: Some(Stopped { effect: VoiceEffect::WalkieTalkie, was_on: true, by: Some(Recorder { name: "Teams".into(), exe: Some("ms-teams.exe".into()) }) }) };
        let json = r#"{"on":null,"stopped":{"effect":"walkieTalkie","was_on":true,"by":{"name":"Teams","exe":"ms-teams.exe"}}}"#;
        assert_eq!(serde_json::to_string(&state).unwrap(), json);
    }
}
