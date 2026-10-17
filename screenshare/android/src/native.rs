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
    import_class: GlobalRef,
}
static ACTIVITY: OnceLock<Activity> = OnceLock::new();

#[no_mangle]
pub extern "system" fn Java_dev_flint_FlintActivity_nativeSetActivity(
    env: JNIEnv,
    _: JClass,
    object: JObject,
) {
    let class = env
        .get_object_class(&object)
        .and_then(|class| env.new_global_ref(class));
    if let (Ok(vm), Ok(object), Ok(import_class)) =
        (env.get_java_vm(), env.new_global_ref(object), class)
    {
        if let Some(activity) = ACTIVITY.get() {
            *activity.object.lock().unwrap() = Some(object);
        } else {
            let _ = ACTIVITY.set(Activity {
                vm,
                object: Mutex::new(Some(object)),
                import_class,
            });
        }
    }
}

pub fn request(action: &str, payload: &str) -> Result<String, String> {
    let activity = ACTIVITY.get().ok_or("Android activity is not ready.")?;
    let import_action = action.starts_with("import");
    let object = activity.object.lock().unwrap().clone();
    if !import_action && object.is_none() {
        return Err("Android activity closed.".into());
    }
    let mut env = activity
        .vm
        .attach_current_thread()
        .map_err(|e| e.to_string())?;
    // The native UI thread remains attached: JNI locals otherwise retain each
    // returned String/byte[] until process exit, including every video frame.
    let text: String = env
        .with_local_frame(16, |env| {
            let action = JObject::from(env.new_string(action)?);
            let payload = JObject::from(env.new_string(payload)?);
            let arguments = [JValue::Object(&action), JValue::Object(&payload)];
            let signature = "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;";
            let result = if import_action {
                // A class reference does not retain an Activity. Leases must still
                // release after onDestroy and during Activity recreation.
                let class: &JClass = activity.import_class.as_obj().into();
                env.call_static_method(class, "importRequest", signature, &arguments)?
            } else {
                env.call_method(
                    object.as_ref().unwrap().as_obj(),
                    "request",
                    signature,
                    &arguments,
                )?
            }
            .l()?;
            let result = JString::from(result);
            let text: String = env.get_string(&result)?.into();
            Ok::<_, jni::errors::Error>(text)
        })
        .map_err(|error| {
            let _ = env.exception_clear();
            error.to_string()
        })?;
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
    let pixels = frame_pixels(path, position_ms, width, height)?;
    Ok(slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(&pixels, width, height)))
}

pub fn frame_pixels(
    path: &str,
    position_ms: i64,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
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
    let pixels = env.with_local_frame(16, |env| {
        let path = JObject::from(env.new_string(path)?);
        let result = env.call_method(object.as_obj(), "frame", "(Ljava/lang/String;JII)[B",
            &[JValue::Object(&path), JValue::Long(position_ms), JValue::Int(width as i32), JValue::Int(height as i32)])?.l()?;
        if result.is_null() { return Ok::<_, jni::errors::Error>(None); }
        Ok(Some(env.convert_byte_array(jni::objects::JByteArray::from(result))?))
    }).map_err(|error| { let _ = env.exception_clear(); error.to_string() })?
      .ok_or("Preview is not available yet.")?;
    if pixels.len() != width as usize * height as usize * 4 {
        return Err("Invalid preview frame.".into());
    }
    Ok(pixels)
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

// Bounded regression entry, package-private Java declaration, no external IPC.
#[no_mangle]
pub extern "system" fn Java_dev_flint_FlintActivity_nativeVideoReadbackCheck(
    env: JNIEnv, _: JClass, samples: jni::sys::jint,
) -> jni::sys::jstring {
    let mut read = 0; let mut colors = Vec::new();
    for _ in 0..samples.clamp(1, 1500) {
        let _ = request("clock", "");
        if let Ok(bytes) = frame_pixels("rtc", 0, 960, 540) {
            read += 1;
            if colors.is_empty() {
                for x in [120usize,360,600,840] {
                    let i=(270*960+x)*4;
                    colors.push([bytes[i],bytes[i+1],bytes[i+2]]);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let result=serde_json::json!({"readback_frames":read,"rgb":colors}).to_string();
    env.new_string(result).map(|s|s.into_raw()).unwrap_or(std::ptr::null_mut())
}
