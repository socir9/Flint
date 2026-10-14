//! Scoped physical phone / Windows loopback acceptance; no microphone input.
use std::{io::{self,Read},time::Duration};
fn main() {
 let mut input=String::new();io::stdin().read_to_string(&mut input).unwrap();let v:serde_json::Value=serde_json::from_str(&input).unwrap();
 tokio::runtime::Runtime::new().unwrap().block_on(async {
  if v["mode"].as_str()==Some("capture-only") {
   let stop=tokio_util::sync::CancellationToken::new();let mut input=screenshare::screen_audio::start(stop.clone()).await.unwrap();
   let mut samples=0;let mut nonzero=0;let mut peak=0u16;
   let until=tokio::time::Instant::now()+Duration::from_secs(v["capture_seconds"].as_u64().unwrap_or(6).clamp(1,60));
   while let Ok(Some(pcm))=tokio::time::timeout_at(until,input.samples.recv()).await {
    for sample in pcm {samples+=1;peak=peak.max(sample.unsigned_abs());if sample.unsigned_abs()>128{nonzero+=1;}}
   }
   stop.cancel();drop(input.samples);let _=input.done.await;
   println!("{}",serde_json::json!({"samples":samples,"nonzero":nonzero,"peak":peak}));assert!(nonzero>10000,"Loopback must capture the generated playback tone");return;
  }
  let rtc=screenshare::rtc::Rtc::connect_device_fixture(v["url"].as_str().unwrap(),v["token"].as_str().unwrap()).await.unwrap();
  let outgoing=v["mode"].as_str()==Some("pc-to-phone");
  if outgoing { rtc.publish_device_loopback_audio().await.expect("Production Windows loopback capture must start"); }
  let until=std::time::Instant::now()+Duration::from_secs(65);
  while std::time::Instant::now()<until {
   if outgoing { tokio::time::sleep(Duration::from_secs(22)).await;break; }
   if rtc.synthetic_observations().get("screen_audio").is_some_and(|s|s.nonzero_frames>=200) { break; }
   tokio::time::sleep(Duration::from_millis(100)).await;
  }
  if std::env::var("SCREENSHARE_TEST_REAL_PLAYOUT").as_deref()==Ok("1") { tokio::time::sleep(Duration::from_secs(5)).await; }
  let observations=rtc.synthetic_observations();
  if !outgoing { assert!(observations.get("screen_audio").is_some_and(|s|s.nonzero_frames>=200),"Actual application audio must arrive on the screen-audio source"); }
  println!("{}",serde_json::json!({"result":"PASS","mode":v["mode"],"audio":observations}));rtc.close().await;
 });
}
