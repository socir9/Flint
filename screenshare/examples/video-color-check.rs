use libwebrtc::video_frame::native::VideoFrameBufferExt;
use libwebrtc::video_frame::{I420Buffer,VideoFormatType};
fn main(){
 for (name,y,u,v) in [("red",81,90,240),("green",145,54,34),("blue",41,240,110),("gray",126,128,128)] {
  let mut b=I420Buffer::new(2,2);let(a,c,d)=b.data_mut();a.fill(y);c.fill(u);d.fill(v);
  for format in [VideoFormatType::ABGR] {let mut dst=[0u8;16];b.to_argb(format,&mut dst,8,2,2);assert_eq!(dst[3],255);println!("{name} {format:?} {:?}",&dst[..4]);}
 }
}
