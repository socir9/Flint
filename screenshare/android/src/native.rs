//! Android JNI boundary. Pickers run on Android's UI thread; waiting and media
//! decoding are confined to workers. No desktop executable is required.
use jni::{
    objects::{GlobalRef, JClass, JObject, JString, JValue},
    JNIEnv, JavaVM,
};
use std::{
    path::PathBuf,
    sync::{Mutex, OnceLock},
    time::Duration,
};

struct Activity {
    vm: JavaVM,
    object: Mutex<Option<GlobalRef>>,
}
static ACTIVITY: OnceLock<Activity> = OnceLock::new();

#[no_mangle]
pub extern "system" fn Java_dev_flint_FlintActivity_nativeSetActivity(
    env: JNIEnv,
    _: JClass,
    object: JObject,
) {
    if let (Ok(vm), Ok(object)) = (env.get_java_vm(), env.new_global_ref(object)) {
        if let Some(activity) = ACTIVITY.get() {
            *activity.object.lock().unwrap() = Some(object);
        } else {
            let _ = ACTIVITY.set(Activity {
                vm,
                object: Mutex::new(Some(object)),
            });
        }
    }
}

pub fn request(action: &str, payload: &str) -> Result<String, String> {
    let activity = ACTIVITY.get().ok_or("Android activity is not ready.")?;
    let object = activity
        .object
        .lock()
        .unwrap()
        .clone()
        .ok_or("Android activity closed.")?;
    let mut env = activity
        .vm
        .attach_current_thread()
        .map_err(|e| e.to_string())?;
    let action = env.new_string(action).map_err(|e| e.to_string())?;
    let payload = env.new_string(payload).map_err(|e| e.to_string())?;
    let action_object = JObject::from(action);
    let payload_object = JObject::from(payload);
    let result = env.call_method(
        object.as_obj(),
        "request",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        &[
            JValue::Object(&action_object),
            JValue::Object(&payload_object),
        ],
    );
    let result = match result {
        Ok(result) => result.l().map_err(|e| e.to_string())?,
        Err(error) => {
            let _ = env.exception_clear();
            return Err(error.to_string());
        }
    };
    let result = JString::from(result);
    let text: String = env.get_string(&result).map_err(|e| e.to_string())?.into();
    if let Some(error) = text.strip_prefix("ERROR:") {
        Err(error.into())
    } else {
        Ok(text)
    }
}

pub fn wait(action: &str, payload: &str) -> Result<Option<String>, String> {
    let ticket = request(action, payload)?;
    // Call only on a worker: the system picker can remain open indefinitely.
    loop {
        let result = request("result", &ticket)?;
        if result == "PENDING" {
            std::thread::sleep(Duration::from_millis(80));
            continue;
        }
        return Ok(if result.is_empty() {
            None
        } else {
            Some(result)
        });
    }
}
pub fn pick(mime: &str) -> Result<Option<PathBuf>, String> {
    wait("pick", mime).map(|p| p.map(PathBuf::from))
}

pub fn frame(
    path: &str,
    position_ms: i64,
    width: u32,
    height: u32,
) -> Result<slint::Image, String> {
    let activity = ACTIVITY.get().ok_or("Android activity is not ready.")?;
    let object = activity
        .object
        .lock()
        .unwrap()
        .clone()
        .ok_or("Android activity closed.")?;
    let mut env = activity
        .vm
        .attach_current_thread()
        .map_err(|e| e.to_string())?;
    let path = JObject::from(env.new_string(path).map_err(|e| e.to_string())?);
    let result = env.call_method(
        object.as_obj(),
        "frame",
        "(Ljava/lang/String;JII)[B",
        &[
            JValue::Object(&path),
            JValue::Long(position_ms),
            JValue::Int(width as i32),
            JValue::Int(height as i32),
        ],
    );
    let result = match result {
        Ok(value) => value.l().map_err(|e| e.to_string())?,
        Err(error) => {
            let _ = env.exception_clear();
            return Err(error.to_string());
        }
    };
    if result.is_null() {
        return Err("Preview is not available yet.".into());
    }
    let pixels = env
        .convert_byte_array(jni::objects::JByteArray::from(result))
        .map_err(|e| e.to_string())?;
    if pixels.len() != width as usize * height as usize * 4 {
        return Err("Invalid preview frame.".into());
    }
    Ok(slint::Image::from_rgba8(
        slint::SharedPixelBuffer::clone_from_slice(&pixels, width, height),
    ))
}

#[no_mangle]
pub extern "system" fn Java_dev_flint_FlintActivity_nativeBack(_: JNIEnv, _: JClass) {
    crate::mobile::back();
}

#[no_mangle]
pub extern "system" fn Java_dev_flint_FlintActivity_nativeClearActivity(env: JNIEnv, _: JClass, closing: JObject) {
    if let Some(activity) = ACTIVITY.get() {
        let mut current=activity.object.lock().unwrap();
        if current.as_ref().is_some_and(|object| env.is_same_object(object.as_obj(), &closing).unwrap_or(false)) {
            current.take();
        }
    }
}
