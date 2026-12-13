use jni::{
    EnvUnowned, JavaVM, jni_sig, jni_str,
    objects::{Global, JByteArray, JClass, JObject, JString, JValue},
};
use std::{net::Ipv4Addr, sync::OnceLock};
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

/// Hands the board address and pairing token to the usage monitor.
pub fn save_board(address: &str, token: &str) -> Result<(), String> {
    let app = APP.get().ok_or("Android activity unavailable")?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr().cast();
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        let address = JString::from_str(env, address)?;
        let token = JString::from_str(env, token)?;
        env.call_method(
            activity.as_ref(),
            jni_str!("saveBoard"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
            &[JValue::Object(address.as_ref()), JValue::Object(token.as_ref())],
        )?;
        Ok(())
    })
    .map_err(|error: jni::errors::Error| error.to_string())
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
            &[JValue::Object(ssid.as_ref()), JValue::Object(password.as_ref())],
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
            .call_method(activity.as_ref(), jni_str!("installedVersion"), jni_sig!("()J"), &[])?
            .j()?;
        Ok(code as u64)
    })
    .map_err(|error: jni::errors::Error| error.to_string())
}

/// Hands a verified APK to Android's installer; returns the message to show.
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
        Ok(env.cast_local::<JString>(result)?.try_to_string(env)?)
    })
    .map_err(|error: jni::errors::Error| error.to_string())
}

pub fn open_limits() -> Result<(), String> {
    let app = APP.get().ok_or("Android activity unavailable")?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr().cast();
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        env.call_method(
            activity.as_ref(),
            jni_str!("openLimits"),
            jni_sig!("()V"),
            &[],
        )?;
        Ok(())
    })
    .map_err(|error: jni::errors::Error| error.to_string())
}

pub fn call(scan: bool) -> Result<Option<String>, String> {
    let app = APP.get().ok_or("Camera unavailable")?;
    // AndroidApp owns the VM and activity reference for this call.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr().cast();
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        if scan {
            env.call_method(activity.as_ref(), jni_str!("scan"), jni_sig!("()V"), &[])?;
            return Ok(None);
        }
        let result = env
            .call_method(
                activity.as_ref(),
                jni_str!("takeScan"),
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

#[unsafe(no_mangle)]
extern "system" fn Java_dev_cybercat_companion_CompanionActivity_decode<'a>(
    mut env: EnvUnowned<'a>,
    _: JClass<'a>,
    width: i32,
    height: i32,
    frame: JByteArray<'a>,
) -> JString<'a> {
    env.with_env(|env| -> jni::errors::Result<_> {
        let mut address = None;
        if (1..=2048).contains(&width) && (1..=2048).contains(&height) {
            let bytes = env.convert_byte_array(&frame)?;
            if let Some(gray) = bytes.get(..width as usize * height as usize) {
                let mut decoder = quircs::Quirc::default();
                for code in decoder
                    .identify(width as usize, height as usize, gray)
                    .flatten()
                {
                    if let Ok(data) = code.decode()
                        && let Ok(text) = std::str::from_utf8(&data.payload)
                        && let Some(code) = text.strip_prefix("cybercat:")
                    {
                        let (ip, token) = code.split_once('#').unwrap_or((code, ""));
                        if let Ok(ip) = ip.parse::<Ipv4Addr>()
                            && token.len() <= 32
                            && token.bytes().all(|b| b.is_ascii_hexdigit())
                        {
                            address = Some(if token.is_empty() { ip.to_string() } else { format!("{ip}#{token}") });
                            break;
                        }
                    }
                }
            }
        }
        JString::from_str(env, address.unwrap_or_default())
    })
    .resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}
