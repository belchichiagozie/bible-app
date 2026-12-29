//! Android: the entry point, and what needs the system's own services.
//!
//! There is no Java here, so no file picker can answer back. Files come in through "Open with" or
//! "Share" instead, each of which starts this activity with the file in its intent.
use crate::{app::App, plan, store, translations};
use eframe::egui;
use jni::{
    Env, JavaVM, jni_sig, jni_str,
    errors::Result,
    objects::{JObject, JString, JValue},
};
use std::{
    fs::File,
    io::{self, Read, Write},
    os::fd::FromRawFd,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};
use winit::platform::android::activity::AndroidApp;

pub const HAS_FILE_DIALOGS: bool = false;
pub const HOW_TO_ADD: &str =
    "To add an XML Bible or a reading plan, find the file in your Files app, then choose “Open with” or “Share”, and Study Bible.";
pub const HOW_TO_RESTORE: &str =
    "Export saves to your Downloads folder. To restore, open the backup from your Files app with Study Bible.";

static APP: OnceLock<AndroidApp> = OnceLock::new();
static RUNNING: AtomicBool = AtomicBool::new(false);
static ARRIVED: AtomicBool = AtomicBool::new(false);
static BACKUP: Mutex<Option<String>> = Mutex::new(None);
static MESSAGE: Mutex<String> = Mutex::new(String::new());
static SCREEN: OnceLock<egui::Context> = OnceLock::new();

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info));
    if let Some(folder) = app.internal_data_path() {
        store::set_folder(folder);
    }
    if let Err(e) = with_activity(&app, receive) {
        log::error!("could not read the file sent: {e}");
    }
    if RUNNING.swap(true, Ordering::SeqCst) {
        // Another activity has the window; this one only brought it a file.
        with_activity(&app, |env, activity| {
            env.call_method(activity, jni_str!("finish"), jni_sig!("()V"), &[]).map(drop)
        })
        .ok();
        if let Some(ctx) = SCREEN.get() {
            ctx.request_repaint();
        }
        return;
    }
    APP.set(app.clone()).ok();
    let options = eframe::NativeOptions { android_app: Some(app), ..Default::default() };
    let result = eframe::run_native(
        crate::TITLE,
        options,
        Box::new(|cc| {
            SCREEN.set(cc.egui_ctx.clone()).ok();
            Ok(Box::new(App::new(&cc.egui_ctx)))
        }),
    );
    if let Err(e) = result {
        log::error!("{e}");
    }
    // The window system can start only once in a process, so the next launch needs a new one.
    std::process::exit(0);
}

fn with_activity<T>(app: &AndroidApp, run: impl FnOnce(&mut Env, &JObject) -> Result<T>) -> Result<T> {
    // SAFETY: both pointers come from the running activity, which outlives this call.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let result = run(env, &activity);
        if result.is_err() {
            env.exception_clear();
        }
        std::mem::forget(activity); // borrowed, not ours to release
        result
    })
}

fn string(env: &mut Env, object: JObject) -> Result<String> {
    if object.is_null() {
        return Ok(String::new());
    }
    env.cast_local::<JString>(object)?.try_to_string(env)
}

/// The contents of a `content://` address.
fn open<'a>(env: &mut Env<'a>, activity: &JObject, uri: &JObject, mode: &str) -> Result<Option<File>> {
    let resolver = resolver(env, activity)?;
    let mode = env.new_string(mode)?;
    let sig = jni_sig!("(Landroid/net/Uri;Ljava/lang/String;)Landroid/os/ParcelFileDescriptor;");
    let args = [JValue::Object(uri), JValue::Object(&mode)];
    let file = env.call_method(&resolver, jni_str!("openFileDescriptor"), sig, &args)?.l()?;
    if file.is_null() {
        return Ok(None);
    }
    let fd = env.call_method(&file, jni_str!("detachFd"), jni_sig!("()I"), &[])?.i()?;
    // SAFETY: `detachFd` hands the descriptor over to us.
    Ok(Some(unsafe { File::from_raw_fd(fd) }))
}

fn resolver<'a>(env: &mut Env<'a>, activity: &JObject) -> Result<JObject<'a>> {
    let sig = jni_sig!("()Landroid/content/ContentResolver;");
    env.call_method(activity, jni_str!("getContentResolver"), sig, &[])?.l()
}

fn file_name(env: &mut Env, activity: &JObject, uri: &JObject) -> Result<String> {
    let resolver = resolver(env, activity)?;
    let null = JObject::null();
    let sig = jni_sig!(
        "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;"
    );
    let args = [uri, &null, &null, &null, &null].map(JValue::Object);
    let cursor = env.call_method(&resolver, jni_str!("query"), sig, &args)?.l()?;
    if cursor.is_null() {
        return Ok(String::new());
    }
    let mut name = String::new();
    if env.call_method(&cursor, jni_str!("moveToFirst"), jni_sig!("()Z"), &[])?.z()? {
        let column = env.new_string("_display_name")?;
        let args = [JValue::Object(&column)];
        let column = env.call_method(&cursor, jni_str!("getColumnIndex"), jni_sig!("(Ljava/lang/String;)I"), &args)?.i()?;
        if column >= 0 {
            let sig = jni_sig!("(I)Ljava/lang/String;");
            let text = env.call_method(&cursor, jni_str!("getString"), sig, &[JValue::Int(column)])?.l()?;
            name = string(env, text)?;
        }
    }
    env.call_method(&cursor, jni_str!("close"), jni_sig!("()V"), &[])?;
    Ok(name)
}

/// Take in the file this activity was started with, if any.
fn receive(env: &mut Env, activity: &JObject) -> Result<()> {
    let intent = env.call_method(activity, jni_str!("getIntent"), jni_sig!("()Landroid/content/Intent;"), &[])?.l()?;
    if intent.is_null() {
        return Ok(());
    }
    let action = env.call_method(&intent, jni_str!("getAction"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
    let uri = match string(env, action)?.as_str() {
        "android.intent.action.VIEW" => {
            env.call_method(&intent, jni_str!("getData"), jni_sig!("()Landroid/net/Uri;"), &[])?.l()?
        }
        "android.intent.action.SEND" => {
            let key = env.new_string("android.intent.extra.STREAM")?;
            let sig = jni_sig!("(Ljava/lang/String;)Landroid/os/Parcelable;");
            env.call_method(&intent, jni_str!("getParcelableExtra"), sig, &[JValue::Object(&key)])?.l()?
        }
        _ => return Ok(()),
    };
    if uri.is_null() {
        return Ok(());
    }
    let name = file_name(env, activity, &uri).unwrap_or_else(|_| {
        env.exception_clear();
        String::new()
    });
    let mut text = String::new();
    let read = open(env, activity, &uri, "r")?.map(|mut file| file.read_to_string(&mut text));
    let message = if matches!(read, Some(Ok(_))) { take_in(&name, text) } else { format!("Could not read {name}.") };
    *MESSAGE.lock().unwrap() = message;
    ARRIVED.store(true, Ordering::SeqCst);
    Ok(())
}

fn take_in(name: &str, text: String) -> String {
    if text.trim_start_matches('\u{feff}').trim_start().starts_with('{') {
        *BACKUP.lock().unwrap() = Some(text);
        return String::new();
    }
    if plan::is_plan(name) {
        return match plan::add(name, &text) {
            Ok(title) => format!("Added {title}."),
            Err(e) => format!("{name} is not a reading plan: {e}."),
        };
    }
    let stem = if name.to_lowercase().ends_with(".xml") { &name[..name.len() - 4] } else { name };
    let file = format!("{}.xml", if stem.is_empty() { "Bible" } else { stem });
    if translations::parse(&text).is_none() {
        return format!("Not a Bible in the expected XML format: {name}.");
    }
    match translations::save(&file, &text) {
        Ok(()) => format!("Added {}.", translations::label(&file)),
        Err(e) => format!("Could not add {name}: {e}"),
    }
}

/// Whether files have come from another app.
pub fn take_arrivals() -> bool {
    ARRIVED.swap(false, Ordering::SeqCst)
}

pub fn take_message() -> String {
    std::mem::take(&mut *MESSAGE.lock().unwrap())
}

pub fn take_backup() -> Option<String> {
    BACKUP.lock().unwrap().take()
}

/// Save a backup in the Downloads folder.
pub fn export(json: &str) -> io::Result<Option<String>> {
    const NAME: &str = "study-bible-notes.json";
    let app = APP.get().ok_or_else(|| io::Error::other("the app is still starting"))?;
    let file = with_activity(app, |env, activity| {
        let values = env.new_object(jni_str!("android/content/ContentValues"), jni_sig!("()V"), &[])?;
        for (key, value) in [("_display_name", NAME), ("mime_type", "application/json"), ("relative_path", "Download")] {
            let (key, value) = (env.new_string(key)?, env.new_string(value)?);
            let sig = jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V");
            env.call_method(&values, jni_str!("put"), sig, &[JValue::Object(&key), JValue::Object(&value)])?;
        }
        let address = env.new_string("content://media/external/downloads")?;
        let sig = jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;");
        let class = jni_str!("android/net/Uri");
        let downloads = env.call_static_method(class, jni_str!("parse"), sig, &[JValue::Object(&address)])?.l()?;
        let resolver = resolver(env, activity)?;
        let sig = jni_sig!("(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;");
        let args = [JValue::Object(&downloads), JValue::Object(&values)];
        let uri = env.call_method(&resolver, jni_str!("insert"), sig, &args)?.l()?;
        if uri.is_null() { Ok(None) } else { open(env, activity, &uri, "w") }
    });
    if let Ok(Some(mut file)) = file {
        file.write_all(json.as_bytes())?;
        return Ok(Some("Notes exported to your Downloads folder.".into()));
    }
    // Before Android 10 there is no such list of downloads.
    let folder = app.external_data_path().ok_or_else(|| io::Error::other("there is nowhere to save it"))?;
    std::fs::create_dir_all(&folder)?;
    let path = folder.join(NAME);
    std::fs::write(&path, json)?;
    Ok(Some(format!("Notes exported to {}.", path.display())))
}

pub fn copy(_ctx: &egui::Context, text: String) {
    let Some(app) = APP.get() else { return };
    let copied = with_activity(app, |env, activity| {
        let name = env.new_string("clipboard")?;
        let sig = jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;");
        let clipboard = env.call_method(activity, jni_str!("getSystemService"), sig, &[JValue::Object(&name)])?.l()?;
        let (label, text) = (env.new_string(crate::TITLE)?, env.new_string(&text)?);
        let sig = jni_sig!("(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;");
        let args = [JValue::Object(&label), JValue::Object(&text)];
        let clip = env.call_static_method(jni_str!("android/content/ClipData"), jni_str!("newPlainText"), sig, &args)?.l()?;
        let sig = jni_sig!("(Landroid/content/ClipData;)V");
        env.call_method(&clipboard, jni_str!("setPrimaryClip"), sig, &[JValue::Object(&clip)]).map(drop)
    });
    if let Err(e) = copied {
        log::error!("could not copy: {e}");
    }
}
