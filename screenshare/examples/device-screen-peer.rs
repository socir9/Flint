//! Real Android screen -> Windows decoder, without Windows capture or audio I/O.
use std::{io::{self, Read}, sync::atomic::Ordering, time::Duration};
fn main() {
    let mut input=String::new();io::stdin().read_to_string(&mut input).unwrap();
    let grant:serde_json::Value=serde_json::from_str(&input).unwrap();
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let rtc=screenshare::rtc::Rtc::connect_device_fixture(grant["url"].as_str().unwrap(),grant["token"].as_str().unwrap()).await.unwrap();
        let until=std::time::Instant::now()+Duration::from_secs(90);
        while std::time::Instant::now()<until && rtc.frames_received.load(Ordering::Relaxed)<8 { tokio::time::sleep(Duration::from_millis(100)).await; }
        tokio::time::sleep(Duration::from_secs(5)).await;
        let frame=rtc.remote.lock().unwrap().clone().expect("Android screen frame must reach the Windows production receiver");
        assert!(frame.height>frame.width,"Real phone must send portrait frames");
        let mut colors=std::collections::HashSet::new();
        for pixel in frame.rgba.chunks_exact(4).step_by(17) { colors.insert([pixel[0]/16,pixel[1]/16,pixel[2]/16]); }
        assert!(colors.len()>12,"A flat gray frame is not acceptance");
        assert!(rtc.frames_received.load(Ordering::Relaxed)>=8);
        println!("{}",serde_json::json!({"result":"PASS","width":frame.width,"height":frame.height,"frames":rtc.frames_received.load(Ordering::Relaxed),"color_buckets":colors.len()}));
        rtc.close().await;
    });
}
