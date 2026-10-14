//! Probe only the physical/default multimedia endpoint; virtual cables do not count.
#[cfg(not(windows))]
fn main() { panic!("Windows-only physical endpoint probe"); }
#[cfg(windows)]
fn main() {
 use windows::{Win32::{Media::Audio::*,System::Com::*}};
 unsafe {
  CoInitializeEx(None,COINIT_MULTITHREADED).ok().unwrap();
  let enumerator:IMMDeviceEnumerator=CoCreateInstance(&MMDeviceEnumerator,None,CLSCTX_ALL).unwrap();
  let device=enumerator.GetDefaultAudioEndpoint(eRender,eMultimedia).unwrap();
  let client:IAudioClient=device.Activate(CLSCTX_ALL,None).unwrap();
  let format=WAVEFORMATEX{wFormatTag:1,nChannels:2,nSamplesPerSec:48000,nAvgBytesPerSec:192000,nBlockAlign:4,wBitsPerSample:16,cbSize:0};
  client.Initialize(AUDCLNT_SHAREMODE_SHARED,AUDCLNT_STREAMFLAGS_LOOPBACK|AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,200000,0,&format,None).unwrap();
  let capture:IAudioCaptureClient=client.GetService().unwrap();client.Start().unwrap();
  let seconds=std::env::args().nth(1).and_then(|v|v.parse::<u64>().ok()).unwrap_or(45).clamp(1,60);
  let until=std::time::Instant::now()+std::time::Duration::from_secs(seconds);
  let mut samples=0u64;let mut nonzero=0u64;let mut peak=0u16;
  while std::time::Instant::now()<until {
   while capture.GetNextPacketSize().unwrap()>0 {
    let mut data=std::ptr::null_mut();let mut frames=0;let mut flags=0;
    capture.GetBuffer(&mut data,&mut frames,&mut flags,None,None).unwrap();
    if !data.is_null()&&flags&AUDCLNT_BUFFERFLAGS_SILENT.0 as u32==0 {
     for sample in std::slice::from_raw_parts(data.cast::<i16>(),frames as usize*2) {peak=peak.max(sample.unsigned_abs());if sample.unsigned_abs()>128{nonzero+=1;}}
    }
    samples+=u64::from(frames)*2;capture.ReleaseBuffer(frames).unwrap();
   }
   std::thread::sleep(std::time::Duration::from_millis(5));
  }
  client.Stop().unwrap();
  println!("{}",serde_json::json!({"result":if nonzero>10000{"PASS"}else{"FAIL"},"route":"default_multimedia_endpoint","samples":samples,"nonzero":nonzero,"peak":peak}));
  assert!(nonzero>10000,"Playback must reach the physical/default output, not a virtual cable");
  CoUninitialize();
 }
}
