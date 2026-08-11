use crate::{output::output::IndexDevice, protocol::encode::Encode};
use super::playback_stream::{IndexPlaybackStream,PlaybackStream};


#[derive(Debug)]
pub struct PlaybackStreamInfo{
    pub index: IndexPlaybackStream,
    pub vol: f32,
    pub mute: bool,
    pub name: String,
    pub app_name: String,
    pub device_index: IndexDevice, 
    pub device_name: String,
}

impl PlaybackStreamInfo {
    pub fn new( 
        index: IndexPlaybackStream,
        mute: bool,
        name: String,
        vol: f32,
        app_name: String,
        device_index: IndexDevice, 
        device_name: String
    ) -> Self{
        Self { index, mute, name, vol, app_name, device_index, device_name }
    }   
}

impl Encode for PlaybackStreamInfo{
    fn encode(&self,buf:&mut Vec<u8>) {
        buf.extend_from_slice(&self.index.to_be_bytes());
        buf.extend_from_slice(&self.vol.to_be_bytes());
        buf.push(self.mute as u8);

        buf.extend_from_slice(&(self.name.len() as u16).to_be_bytes());
        buf.extend_from_slice(self.name.as_bytes());

        buf.extend_from_slice(&(self.app_name.len() as u16).to_be_bytes());
        buf.extend_from_slice(self.app_name.as_bytes());

        buf.extend_from_slice(&self.device_index.to_be_bytes());
        buf.extend_from_slice(&(self.device_name.len() as u16).to_be_bytes());
        buf.extend_from_slice(self.device_name.as_bytes());
    }
}



#[derive(Debug)]
pub enum Request{
    GetPlaybacks
}