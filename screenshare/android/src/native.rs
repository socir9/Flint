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
// A Class reference keeps static import ownership available without retaining an Activity.
static IMPORT_CLASS: OnceLock<GlobalRef> = OnceLock::new();
// Only the application-context owner is retained across Activity destruction.
static SERVICES: OnceLock<Activity> = OnceLock::new();

#[no_mangle]
pub extern "system" fn Java_dev_flint_CallSession_nativeSetSession(
    env: JNIEnv,
    _: JClass,
    object: JObject,
) {
    if let (Ok(vm), Ok(object)) = (env.get_java_vm(), env.new_global_ref(object)) {
        let _ = SERVICES.set(Activity {
            vm,
            object: Mutex::new(Some(object)),
        });
    }
}

#[no_mangle]
pub extern "system" fn Java_dev_flint_CallSession_nativeEndCall(
    mut env: JNIEnv,
    _: JClass,
    id: JString,
) {
    if let Ok(id) = env.get_string(&id) {
        crate::mobile::end_call(&String::from(id));
    }
}

fn owner(process_owned: bool) -> Result<&'static Activity, String> {
    (if process_owned {
        SERVICES.get()
    } else {
        ACTIVITY.get()
    })
    .ok_or_else(|| "Android service owner is not ready.".into())
}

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
        let _ = IMPORT_CLASS.set(import_class);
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

#[derive(Debug, PartialEq, Eq)]
enum RequestOwner {
    Process,
    Imports,
    Activity,
}
fn request_owner(action: &str) -> RequestOwner {
    if action.starts_with("import") {
        RequestOwner::Imports
    } else if action.starts_with("rtc")
        || matches!(
            action,
            "audioRoute" | "files" | "sessionRead" | "sessionWrite" | "sessionClear"
        )
    {
        RequestOwner::Process
    } else {
        RequestOwner::Activity
    }
}

pub fn request(action: &str, payload: &str) -> Result<String, String> {
    let target = request_owner(action);
    let activity = owner(target == RequestOwner::Process)?;
    let object = activity.object.lock().unwrap().clone();
    // Only static import requests may survive a cleared Activity reference.
    let import_class = if target == RequestOwner::Imports {
        Some(
            IMPORT_CLASS
                .get()
                .ok_or("Android import owner is not ready.")?,
        )
    } else {
        if object.is_none() {
            return Err("Android activity closed.".into());
        }
        None
    };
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
            let result = if let Some(import_class) = import_class {
                // A class reference does not retain an Activity. Leases must still
                // release after onDestroy and during Activity recreation.
                let class: &JClass = import_class.as_obj().into();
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
    Ok(slint::Image::from_rgba8(
        slint::SharedPixelBuffer::clone_from_slice(&pixels, width, height),
    ))
}

pub fn frame_buffer(
    path: &str,
    position_ms: i64,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    frame_pixels_method("frame", path, position_ms, width, height)
}
/// Thumbnail retrievers are per-job and released in Java, separate from playback.
pub fn thumbnail_pixels(
    path: &str,
    width: u32,
    height: u32,
    image: bool,
) -> Result<Vec<u8>, String> {
    frame_pixels_method(
        if image {
            "thumbnailImage"
        } else {
            "thumbnailVideo"
        },
        path,
        0,
        width,
        height,
    )
}
fn frame_pixels_method(
    method: &str,
    path: &str,
    position_ms: i64,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    // Only RTC frame reads are process-owned. Thumbnail methods are instance
    // methods on Activity even if a caller supplies an RTC-looking path.
    let activity = owner(method == "frame" && matches!(path, "rtc" | "rtcLocal"))?;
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
    let pixels = env
        .with_local_frame(16, |env| {
            let path = JObject::from(env.new_string(path)?);
            let result = env
                .call_method(
                    object.as_obj(),
                    method,
                    "(Ljava/lang/String;JII)[B",
                    &[
                        JValue::Object(&path),
                        JValue::Long(position_ms),
                        JValue::Int(width as i32),
                        JValue::Int(height as i32),
                    ],
                )?
                .l()?;
            if result.is_null() {
                return Ok::<_, jni::errors::Error>(None);
            }
            Ok(Some(env.convert_byte_array(
                jni::objects::JByteArray::from(result),
            )?))
        })
        .map_err(|error| {
            let _ = env.exception_clear();
            error.to_string()
        })?
        .ok_or("Preview is not available yet.")?;
    if pixels.len() != width as usize * height as usize * 4 {
        return Err("Invalid preview frame.".into());
    }
    Ok(slint::SharedPixelBuffer::clone_from_slice(&pixels, width, height))
}

#[no_mangle]
pub extern "system" fn Java_dev_flint_FlintActivity_nativeBack(_: JNIEnv, _: JClass) {
    crate::mobile::back();
}

#[no_mangle]
pub extern "system" fn Java_dev_flint_FlintActivity_nativeClearActivity(
    env: JNIEnv,
    _: JClass,
    closing: JObject,
) {
    if let Some(activity) = ACTIVITY.get() {
        let mut current = activity.object.lock().unwrap();
        if current.as_ref().is_some_and(|object| {
            env.is_same_object(object.as_obj(), &closing)
                .unwrap_or(false)
        }) {
            current.take();
        }
    }
}

// Bounded regression entry, package-private Java declaration, no external IPC.
#[no_mangle]
pub extern "system" fn Java_dev_flint_FlintActivity_nativeVideoReadbackCheck(
    env: JNIEnv,
    _: JClass,
    samples: jni::sys::jint,
) -> jni::sys::jstring {
    let mut read = 0;
    let mut colors = Vec::new();
    for _ in 0..samples.clamp(1, 1500) {
        let _ = request("clock", "");
        if let Ok(frame) = frame_buffer("rtc", 0, 960, 540) {
            let bytes = frame.as_bytes();
            read += 1;
            if colors.is_empty() {
                for x in [120usize, 360, 600, 840] {
                    let i = (270 * 960 + x) * 4;
                    colors.push([bytes[i], bytes[i + 1], bytes[i + 2]]);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let result = serde_json::json!({"readback_frames":read,"rgb":colors}).to_string();
    env.new_string(result)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[cfg(test)]
mod ownership_tests {
    use super::{request_owner, RequestOwner};

    #[test]
    fn calls_and_session_storage_stay_process_owned() {
        for action in [
            "rtcConnect",
            "rtcClose",
            "rtcMute",
            "rtcState",
            "audioRoute",
            "files",
            "sessionRead",
            "sessionWrite",
            "sessionClear",
        ] {
            assert_eq!(request_owner(action), RequestOwner::Process, "{action}");
        }
    }
    #[test]
    fn import_leases_use_static_owner_and_visual_work_uses_activity() {
        for action in [
            "importRoot",
            "importAccount",
            "importClaim",
            "importRelease",
            "importCleanup",
            "importStats",
        ] {
            assert_eq!(request_owner(action), RequestOwner::Imports, "{action}");
        }
        for action in [
            "pick",
            "result",
            "background",
            "shutdown",
            "mediaState",
            "thumbnailImage",
            "thumbnailVideo",
        ] {
            assert_eq!(request_owner(action), RequestOwner::Activity, "{action}");
        }
    }
}
