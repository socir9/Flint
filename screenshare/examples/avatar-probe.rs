//! Read-only avatar flow for the current protected session. Never prints account data.
use screenshare::network::{api::ApiClient,endpoints::Endpoints,vault::SystemVault,models};
use std::{sync::Arc,path::PathBuf};
fn main(){
 struct Headless;impl slint::platform::Platform for Headless{fn create_window_adapter(&self)->Result<std::rc::Rc<dyn slint::platform::WindowAdapter>,slint::PlatformError>{Ok(slint::platform::software_renderer::MinimalSoftwareWindow::new(slint::platform::software_renderer::RepaintBufferType::NewBuffer))}}
 slint::platform::set_platform(Box::new(Headless)).unwrap();
let profile=PathBuf::from(std::env::args().nth(1).unwrap());let ep=Endpoints::new("https://ghostdrive.zapto.org/api/v1/",false).unwrap();let vault=SystemVault::for_profile(ep.api.to_string(),profile.clone());let api=ApiClient::new(ep,vault).unwrap();let rt=tokio::runtime::Runtime::new().unwrap();rt.block_on(async{
 let Ok(Some(me))=api.restore().await else{println!("{}",serde_json::json!({"session_available":false}));return};
 if let Some(id)=me.avatar_storage_id {
  let local=std::fs::read(profile.join("profiles").join(me.id.to_string()).join("profile.json")).ok().and_then(|v|serde_json::from_slice::<serde_json::Value>(&v).ok()).and_then(|v|v["picture"].as_str().map(PathBuf::from));
  if let Some(local)=local {if let Ok(prepared)=screenshare::profile_images::prepare(&local,false) {if let Ok(file)=api.download_verified_file(id,None,tokio_util::sync::CancellationToken::new(),Arc::new(|_,_|{})).await {let expected=screenshare::media_types::original_image(prepared.path()).unwrap();let actual=screenshare::media_types::original_image(file.file.path()).unwrap();println!("{}",serde_json::json!({"local_matches_server_avatar":expected==actual}));}}}
 }
 let peers:models::Page<models::Conversation>=api.get("direct-conversations").await.unwrap();
 for peer in peers.items.into_iter().flat_map(|c|c.participants){if let Some(id)=peer.avatar_storage_id {let result=api.download_verified_file(id,None,tokio_util::sync::CancellationToken::new(),Arc::new(|_,_|{})).await;
 match result{Ok(file)=>{let decoded=screenshare::media_types::original_image(file.file.path());println!("{}",serde_json::json!({"avatar_download":true,"slint_path_load":slint::Image::load_from_path(file.file.path()).is_ok(),"cache_extension":file.file.path().extension().and_then(|s|s.to_str()),"decoded_dimensions":decoded.ok().map(|v|(v.width(),v.height()))}));},Err(error)=>println!("{}",serde_json::json!({"avatar_download":false,"status":error.status,"code":error.code}))}
 }}
});}
