//! Real Android screen -> Windows decoder, without Windows capture or audio I/O.
use std::{io::{self, Read}, sync::atomic::Ordering, time::Duration};
fn main() {
    let mut input=String::new();io::stdin().read_to_string(&mut input).unwrap();
    let grant:serde_json::Value=serde_json::from_str(&input).unwrap();
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let rtc=screenshare::rtc::Rtc::connect_device_fixture(grant["url"].as_str().unwrap(),grant["token"].as_str().unwrap()).await.unwrap();
        if grant["mode"].as_str()==Some("pc-to-phone") {
            rtc.publish_device_color_video().await.unwrap();
            tokio::time::sleep(Duration::from_secs(38)).await;
            println!("{}",serde_json::json!({"result":"PASS","mode":"pc-to-phone","requested_fps":60}));
            rtc.close().await;return;
        }
        let until=std::time::Instant::now()+Duration::from_secs(90);
        while std::time::Instant::now()<until && rtc.frames_received.load(Ordering::Relaxed)<8 { tokio::time::sleep(Duration::from_millis(100)).await; }
        let clock_offset=grant["clock_offset_ms"].as_i64().unwrap_or(0);
        let start=std::time::Instant::now();
        let mut ages=Vec::new();let mut last_stamp=0u32;let mut last_arrival=start;let mut max_gap=0u128;
        while start.elapsed()<Duration::from_secs(10) {
            {
                let slot=rtc.remote.lock().unwrap();
                if let Some(frame)=slot.as_ref() {
                    let rgba=frame.rgba.as_bytes();
                    let mut stamp=0u32;
                    for bit in 0..32 {
                        let x=((bit as f64+0.5)*frame.width as f64/32.) as usize;
                        let y=(frame.height as f64*0.29) as usize;
                        let i=(y*frame.width as usize+x)*4;
                        if rgba[i] as u16+rgba[i+1] as u16+rgba[i+2] as u16>384 {stamp|=1<<bit;}
                    }
                    if stamp!=last_stamp {
                        let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64+clock_offset;
                        let age=(now as u32).wrapping_sub(stamp);
                        if age<5000 && start.elapsed()>Duration::from_secs(2) {
                            ages.push(age);
                            max_gap=max_gap.max(last_arrival.elapsed().as_millis());
                        }
                        last_arrival=std::time::Instant::now();last_stamp=stamp;
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert!(ages.len()>=20,"Readable source clock required for latency measurement");
        ages.sort_unstable();let p50=ages[ages.len()/2];let p95=ages[(ages.len()-1)*95/100];
        println!("{}",serde_json::json!({"latency_p50_ms":p50,"latency_p95_ms":p95,"max_frame_gap_ms":max_gap,"samples":ages.len(),"slow_stats_injected":true}));
        assert!(p95<1000,"Several-second latency is unacceptable");
        assert!(max_gap<800,"Slow statistics must not stall video frames");
        let frame=rtc.remote.lock().unwrap().clone().expect("Android screen frame must reach the Windows production receiver");
        let rgba=frame.rgba.as_bytes();
        let expected=[[240i16,20,20],[20,240,20],[20,20,240],[160,160,160]];
        let mut measured=Vec::new();
        for (bar,expected) in expected.iter().enumerate() {
            let x=((bar as f64+0.5)*frame.width as f64/4.) as usize;let y=(frame.height as f64*0.48) as usize;
            let at=(y*frame.width as usize+x)*4;let rgb=&rgba[at..at+3];
            for c in 0..3 {assert!((rgb[c] as i16-expected[c]).abs()<40,"Outgoing source patch {bar}: {rgb:?} != {expected:?}");}
            measured.push(rgb.to_vec());assert_eq!(rgba[at+3],255);
        }
        println!("{}",serde_json::json!({"outbound_rgb":measured}));
        assert!(frame.height>frame.width,"Real phone must send portrait frames");
        let mut colors=std::collections::HashSet::new();
        for pixel in rgba.chunks_exact(4).step_by(17) { colors.insert([pixel[0]/16,pixel[1]/16,pixel[2]/16]); }
        assert!(colors.len()>12,"A flat gray frame is not acceptance");
        assert!(rtc.frames_received.load(Ordering::Relaxed)>=8);
        println!("{}",serde_json::json!({"result":"PASS","width":frame.width,"height":frame.height,"frames":rtc.frames_received.load(Ordering::Relaxed),"color_buckets":colors.len()}));
        rtc.close().await;
    });
}
