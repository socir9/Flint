//! Owned Android/Windows acceptance, generated PCM and no Windows devices.
use std::{io::{self,Read},time::Duration};
fn main(){let mut input=String::new();io::stdin().read_to_string(&mut input).unwrap();let v:serde_json::Value=serde_json::from_str(&input).unwrap();let rt=tokio::runtime::Runtime::new().unwrap();rt.block_on(async{
 let rtc=screenshare::rtc::Rtc::connect_device_fixture(v["url"].as_str().unwrap(),v["token"].as_str().unwrap()).await.expect("Fixture connection failed");rtc.publish_synthetic_tone(false,440).await.expect("Fixture publication failed");
 tokio::time::sleep(Duration::from_secs(12)).await;
 println!("{}",serde_json::json!({"connected":rtc.connected.load(std::sync::atomic::Ordering::Acquire),"audio":rtc.synthetic_observations()}));rtc.close().await;
});}
