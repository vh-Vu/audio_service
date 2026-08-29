use crate::{output::output::IndexDevice, protocol::encode::Encode};
use super::playback_stream::{IndexPlaybackStream,PlaybackStream};
use crate::gateway::gateway;
use crate::protocol::gw_bus::{EventMessage,Message};
use crate::protocol::opcode;

#[derive(Debug)]
pub struct PlaybackStreamInfo{
    pub index: IndexPlaybackStream,
    pub vol: f32,
    pub mute: bool,
    pub name: String,
    pub app_name: String,
    pub device_index: IndexDevice, 
}

impl PlaybackStreamInfo {
    pub fn new( 
        index: IndexPlaybackStream,
        mute: bool,
        name: String,
        vol: f32,
        app_name: String,
        device_index: IndexDevice, 
    ) -> Self{
        Self { index, mute, name, vol, app_name, device_index}
    }
    pub fn from(playback_stream: &PlaybackStream, app_name: String ) -> Self{
        const BASE: u32 =  0x10000;

        let base = BASE as f32;
        let avg_vol = playback_stream.volume.avg().0 as f32;
        PlaybackStreamInfo::new(
            playback_stream.index,
            playback_stream.mute,
            playback_stream.name.clone(),
            avg_vol/base,
            app_name,
            playback_stream.sink,
        )
    }   
}

pub enum Event{
    Added(PlaybackStreamInfo),
    Removed(IndexPlaybackStream),
    Updated(PlaybackStreamInfo),
}

impl From<Event> for gateway::MailBox {
    fn from(event: Event) -> Self {
        gateway::MailBox::Business(
            Message::Event(
            EventMessage::Playback(
                event
            ))
        )
    }
}

impl Encode for Event{
    fn encode(&self,buf:&mut Vec<u8>) {
        match self {
            Event::Added(playback_info) =>{
                buf.push(opcode::PLAYBACK_ADDED);
                playback_info.encode(buf);
            },
            Event::Removed(index) =>{
                buf.push(opcode::PLAYBACK_REMOVED);
                buf.extend_from_slice(&index.to_be_bytes());
            },
            Event::Updated(playback_info) =>{
                buf.push(opcode::PLAYBACK_UPDATED);
                playback_info.encode(buf);
            }
        }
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
    }
}



#[derive(Debug)]
pub enum Request{
    GetPlaybacks,
    SetVolume(IndexPlaybackStream,f32),
    SetMute(IndexPlaybackStream),
    SetUnMute(IndexPlaybackStream),
    MovePlayback(IndexPlaybackStream,IndexDevice)
}