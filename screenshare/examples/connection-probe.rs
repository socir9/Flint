//! Device-free transport probe. Scoped fixture grants arrive only on stdin.
use std::io::{self,Read};
use livekit::{Room,RoomOptions};
fn main(){let mut input=String::new();io::stdin().read_to_string(&mut input).unwrap();let v:serde_json::Value=serde_json::from_str(&input).unwrap();let runtime=tokio::runtime::Runtime::new().unwrap();runtime.block_on(async{
 let mut url=url::Url::parse(v["url"].as_str().unwrap()).unwrap();url.set_path("/rtc");url.query_pairs_mut().append_pair("access_token",v["token"].as_str().unwrap()).append_pair("protocol","16").append_pair("sdk","rust").append_pair("version","0.9.3").append_pair("auto_subscribe","1");
 let ws=tokio::time::timeout(std::time::Duration::from_secs(5),tokio_tungstenite::connect_async(url.as_str())).await;
 println!("{}",serde_json::json!({"ws_upgrade":matches!(&ws,Ok(Ok(_)))}));
 if let Ok(Ok((mut socket,_)))=ws{use futures_util::SinkExt;socket.close(None).await.ok();}

 for single in [true,false]{let start=std::time::Instant::now();let mut options=RoomOptions::default();options.single_peer_connection=single;options.auto_subscribe=true;let result=tokio::time::timeout(std::time::Duration::from_secs(12),Room::connect(v["url"].as_str().unwrap(),v["token"].as_str().unwrap(),options)).await;
  match result {Ok(Ok((room,_)))=>{println!("{}",serde_json::json!({"single_pc":single,"connected":true,"elapsed_ms":start.elapsed().as_millis()}));room.close().await.ok();},_=>println!("{}",serde_json::json!({"single_pc":single,"connected":false,"elapsed_ms":start.elapsed().as_millis()}))}
 }
});}
