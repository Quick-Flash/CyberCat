use jni::{
    JavaVM, jni_sig, jni_str,
    objects::{Global, JObject, JString, JValue},
};
use std::sync::OnceLock;
use zgui::app::AndroidApp;

static APP: OnceLock<AndroidApp> = OnceLock::new();

pub fn init(app: &AndroidApp) {
    let _ = APP.set(app.clone());
}

pub fn configure_care(enabled: bool, address: &str, device_id: &str) -> Result<(), String> {
    let app = APP.get().ok_or("Android activity unavailable")?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr().cast();
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        let address = JString::from_str(env, address)?;
        let device_id = JString::from_str(env, device_id)?;
        env.call_method(
            activity.as_ref(),
            jni_str!("setCare"),
            jni_sig!("(ZLjava/lang/String;Ljava/lang/String;)V"),
            &[
                JValue::Bool(enabled),
                JValue::Object(address.as_ref()),
                JValue::Object(device_id.as_ref()),
            ],
        )?;
        Ok(())
    })
    .map_err(|error: jni::errors::Error| error.to_string())
}

/// Shares the board's Wi-Fi address, pairing token, and Bluetooth address with the
/// usage monitor and the care job.
pub fn save_board(address: &str, token: &str, ble: &str) -> Result<(), String> {
    let app = APP.get().ok_or("Android activity unavailable")?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr().cast();
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        let address = JString::from_str(env, address)?;
        let token = JString::from_str(env, token)?;
        let ble = JString::from_str(env, ble)?;
        env.call_method(
            activity.as_ref(),
            jni_str!("saveBoard"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V"),
            &[
                JValue::Object(address.as_ref()),
                JValue::Object(token.as_ref()),
                JValue::Object(ble.as_ref()),
            ],
        )?;
        Ok(())
    })
    .map_err(|error: jni::errors::Error| error.to_string())
}

pub fn ble_allowed() -> Result<bool, String> {
    let app = APP.get().ok_or("Android activity unavailable")?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr().cast();
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        env.call_method(
            activity.as_ref(),
            jni_str!("bleAllowed"),
            jni_sig!("()Z"),
            &[],
        )?
        .z()
    })
    .map_err(|error: jni::errors::Error| error.to_string())
}

/// Shows Android's Bluetooth permission prompt if it is not granted yet.
pub fn request_ble() -> Result<(), String> {
    let app = APP.get().ok_or("Android activity unavailable")?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr().cast();
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        env.call_method(
            activity.as_ref(),
            jni_str!("requestBle"),
            jni_sig!("()V"),
            &[],
        )?;
        Ok(())
    })
    .map_err(|error: jni::errors::Error| error.to_string())
}

/// Bluetooth address of the board advertising this device ID. Blocks up to 15 s.
pub fn ble_find(device_id: &str) -> Result<String, String> {
    let app = APP.get().ok_or("Android activity unavailable")?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let reply = vm
        .attach_current_thread(|env| {
            let raw = app.activity_as_ptr().cast();
            let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
            let id = JString::from_str(env, device_id)?;
            let result = env
                .call_method(
                    activity.as_ref(),
                    jni_str!("bleFind"),
                    jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                    &[JValue::Object(id.as_ref())],
                )?
                .l()?;
            env.cast_local::<JString>(result)?.try_to_string(env)
        })
        .map_err(|error: jni::errors::Error| error.to_string())?;
    ble_reply(reply)
}

/// Status JSON read over Bluetooth from a known address. Blocks up to 12 s.
pub fn ble_read(address: &str) -> Result<String, String> {
    let app = APP.get().ok_or("Android activity unavailable")?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let reply = vm
        .attach_current_thread(|env| {
            let raw = app.activity_as_ptr().cast();
            let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
            let address = JString::from_str(env, address)?;
            let result = env
                .call_method(
                    activity.as_ref(),
                    jni_str!("bleRead"),
                    jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                    &[JValue::Object(address.as_ref())],
                )?
                .l()?;
            env.cast_local::<JString>(result)?.try_to_string(env)
        })
        .map_err(|error: jni::errors::Error| error.to_string())?;
    ble_reply(reply)
}

fn ble_reply(reply: String) -> Result<String, String> {
    match reply.split_once(':') {
        Some(("ok", value)) => Ok(value.to_owned()),
        Some((_, error)) => Err(error.to_owned()),
        None => Err(reply),
    }
}

pub fn setup_wifi(ssid: &str, password: &str) -> Result<(), String> {
    let app = APP.get().ok_or("Android activity unavailable")?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr().cast();
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        let ssid = JString::from_str(env, ssid)?;
        let password = JString::from_str(env, password)?;
        env.call_method(
            activity.as_ref(),
            jni_str!("setupWifi"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
            &[
                JValue::Object(ssid.as_ref()),
                JValue::Object(password.as_ref()),
            ],
        )?;
        Ok(())
    })
    .map_err(|error: jni::errors::Error| error.to_string())
}

pub fn is_foreground() -> Result<bool, String> {
    let app = APP.get().ok_or("Android activity unavailable")?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr().cast();
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        env.call_method(
            activity.as_ref(),
            jni_str!("isForeground"),
            jni_sig!("()Z"),
            &[],
        )?
        .z()
    })
    .map_err(|error: jni::errors::Error| error.to_string())
}

/// Installed versionCode, read from the package manager.
pub fn installed_version() -> Result<u64, String> {
    let app = APP.get().ok_or("Android activity unavailable")?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr().cast();
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        let code = env
            .call_method(
                activity.as_ref(),
                jni_str!("installedVersion"),
                jni_sig!("()J"),
                &[],
            )?
            .j()?;
        Ok(code as u64)
    })
    .map_err(|error: jni::errors::Error| error.to_string())
}

/// Hands a verified APK to Android's installer; returns the message to show.
pub fn open_video() -> Result<(), String> {
    let app = APP.get().ok_or("Android activity unavailable")?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr().cast();
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        env.call_method(
            activity.as_ref(),
            jni_str!("openVideo"),
            jni_sig!("()V"),
            &[],
        )?;
        Ok(())
    })
    .map_err(|error: jni::errors::Error| error.to_string())
}

pub fn install_update(path: &str) -> Result<String, String> {
    let app = APP.get().ok_or("Android activity unavailable")?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr().cast();
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        let path = JString::from_str(env, path)?;
        let result = env
            .call_method(
                activity.as_ref(),
                jni_str!("installUpdate"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                &[JValue::Object(path.as_ref())],
            )?
            .l()?;
        env.cast_local::<JString>(result)?.try_to_string(env)
    })
    .map_err(|error: jni::errors::Error| error.to_string())
}

/// Runs an app-limits command (see Limits.java) and returns the JSON reply.
pub fn limits(command: &str) -> Result<String, String> {
    let app = APP.get().ok_or("Android activity unavailable")?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr().cast();
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        let command = JString::from_str(env, command)?;
        let result = env
            .call_method(
                activity.as_ref(),
                jni_str!("limits"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                &[JValue::Object(command.as_ref())],
            )?
            .l()?;
        env.cast_local::<JString>(result)?.try_to_string(env)
    })
    .map_err(|error: jni::errors::Error| error.to_string())
}

/// Wi-Fi network the phone is on, or empty when Android will not say.
pub fn current_wifi() -> Result<String, String> {
    let app = APP.get().ok_or("Android activity unavailable")?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr().cast();
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        let result = env
            .call_method(
                activity.as_ref(),
                jni_str!("currentWifi"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        env.cast_local::<JString>(result)?.try_to_string(env)
    })
    .map_err(|error: jni::errors::Error| error.to_string())
}

pub fn take_report() -> Result<Option<String>, String> {
    let app = APP.get().ok_or("Android activity unavailable")?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr().cast();
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        let result = env
            .call_method(
                activity.as_ref(),
                jni_str!("takeReport"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        if result.is_null() {
            return Ok(None);
        }
        Ok(Some(env.cast_local::<JString>(result)?.try_to_string(env)?))
    })
    .map_err(|e: jni::errors::Error| e.to_string())
}

pub fn install_firmware(path: &str, device_id: &str) -> Result<String, String> {
    let app = APP.get().ok_or("Android activity unavailable")?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr().cast();
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        let path = JString::from_str(env, path)?;
        let device_id = JString::from_str(env, device_id)?;
        let result = env
            .call_method(
                activity.as_ref(),
                jni_str!("installFirmware"),
                jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"),
                &[
                    JValue::Object(path.as_ref()),
                    JValue::Object(device_id.as_ref()),
                ],
            )?
            .l()?;
        JString::cast_local(env, result)?.try_to_string(env)
    })
    .map_err(|error: jni::errors::Error| error.to_string())
}
