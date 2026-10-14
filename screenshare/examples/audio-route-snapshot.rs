#[cfg(not(windows))]
fn main() { println!("Windows route snapshot is not applicable on this platform."); }
#[cfg(windows)]
// Read-only Windows playback route snapshot, no microphone publication.
fn main() {
 use windows::{core::Interface,Win32::{Media::Audio::*,System::Com::*}};
 unsafe {
  CoInitializeEx(None,COINIT_MULTITHREADED).ok().unwrap();
  let enumerator:IMMDeviceEnumerator=CoCreateInstance(&MMDeviceEnumerator,None,CLSCTX_ALL).unwrap();
  let mut roles=serde_json::Map::new();
  for (name,role) in [("console",eConsole),("multimedia",eMultimedia),("communications",eCommunications)] {
   let endpoint=enumerator.GetDefaultAudioEndpoint(eRender,role).unwrap();let id=endpoint.GetId().unwrap();roles.insert(name.into(),id.to_string().unwrap().into());CoTaskMemFree(Some(id.as_ptr().cast()));
  }
  let audio=livekit::PlatformAudio::new().unwrap();
  let devices:Vec<_>=audio.playout_devices().map(|d|serde_json::json!({"name":d.name,"id":d.id.as_str()})).collect();
  let endpoints=enumerator.EnumAudioEndpoints(eRender,DEVICE_STATE_ACTIVE).unwrap();
  let mut sessions=Vec::new();
  for i in 0..endpoints.GetCount().unwrap() {
   let endpoint=endpoints.Item(i).unwrap();let id=endpoint.GetId().unwrap();let endpoint_id=id.to_string().unwrap();CoTaskMemFree(Some(id.as_ptr().cast()));
   let manager:IAudioSessionManager2=endpoint.Activate(CLSCTX_ALL,None).unwrap();
   let list=manager.GetSessionEnumerator().unwrap();
   for j in 0..list.GetCount().unwrap() {
    let control=list.GetSession(j).unwrap();let details:IAudioSessionControl2=control.cast().unwrap();
    let pid=details.GetProcessId().unwrap_or(0);
    let target=std::env::args().nth(1).and_then(|v|v.parse::<u32>().ok()).unwrap_or(8476);
    if pid!=target {continue;}
    let gain:ISimpleAudioVolume=control.cast().unwrap();
    sessions.push(serde_json::json!({"endpoint":endpoint_id,"pid":pid,"mute":gain.GetMute().unwrap().as_bool(),"gain":gain.GetMasterVolume().unwrap(),"state":control.GetState().unwrap().0}));
   }
  }
  println!("{}",serde_json::json!({"defaults":roles,"outputs":devices,"flint_sessions":sessions}));drop(audio);CoUninitialize();
 }
}
