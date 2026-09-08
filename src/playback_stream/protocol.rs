use crate::protocol::decode::Decode;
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

#[cfg(test)]
mod tests2 {
    use super::*;

    #[test]
    fn playback_convert(){
        let pb = PlaybackStream{
            index: 114,
            sink: 411,
            client: 444,
            mute: false,
            name: "Dư niên".to_string(),
            volume: (libpulse_sys::volume::pa_cvolume{
            channels: 12,
            values: [0; libpulse_sys::sample::PA_CHANNELS_MAX as usize]}).into(),
        };
        let pbif = PlaybackStreamInfo::from(&pb,"mpv".to_string());
        assert_eq!(pbif.index, 114);
        assert_eq!(pbif.device_index, 411);
        assert_eq!(&pbif.app_name, "mpv");
        assert_eq!(&pbif.name, "Dư niên");
    }
}

#[derive(Debug)]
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
impl Decode for Event{
    fn decode(buf: &[u8], offset: usize) -> Self {
        let opcode = buf[0];
        match opcode{
            opcode::PLAYBACK_ADDED => {Event::Added(PlaybackStreamInfo::decode(buf,1))},
            opcode::PLAYBACK_REMOVED => {Event::Removed( u32::from_be_bytes(buf[offset+1..offset+5].try_into().unwrap()))},
            opcode::PLAYBACK_UPDATED => {Event::Updated(PlaybackStreamInfo::decode(buf,1))},
            _ => Event::Removed(u32::MAX)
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


impl Decode for PlaybackStreamInfo{
    fn decode(buf: &[u8], offset: usize) -> Self {
        let index = u32::from_be_bytes(buf[offset..offset+4].try_into().unwrap());
        let vol = f32::from_be_bytes(buf[offset+4..offset+8].try_into().unwrap());
        let mute = buf[offset+8] != 0;
        let len = u16::from_be_bytes(buf[offset+9..offset+11].try_into().unwrap()) as usize;

        let name = String::from_utf8(buf[offset+11..offset+11 + len].to_vec()).unwrap();
        let len = offset + 11 + len;
        let app_len = u16::from_be_bytes(buf[len..len + 2].try_into().unwrap()) as usize;

        let app_name = String::from_utf8(buf[len + 2 ..len + 2 + app_len].to_vec()).unwrap();
        let len = len + 2 + app_len;
        let device_index = u32::from_be_bytes(buf[len..len+4].try_into().unwrap());

        PlaybackStreamInfo{
            index,vol,mute,name,app_name,device_index
        }
        
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_playback() {
        let playback = PlaybackStreamInfo{
            index: 123,
            mute: false,
            name: "Song".to_string(),
            vol: 0.34,
            app_name: "mpv".to_string(),
            device_index: 118, 
        }; 
        let mut buf = Vec::new();
        playback.encode(&mut buf);
        let pb_decode = PlaybackStreamInfo::decode(&buf,0);
        assert_eq!(pb_decode.index,123);
        assert_eq!(pb_decode.device_index,118);
        assert_eq!(pb_decode.mute,false);
        assert_eq!(&pb_decode.name,"Song");
        assert_eq!(&pb_decode.app_name,"mpv");
    }
    #[test]
    fn encode_decode_playback_event() {
        let playback = PlaybackStreamInfo{
            index: 123,
            mute: false,
            name: "Nhạc Hội".to_string(),
            vol: 0.34,
            app_name: "mpv".to_string(),
            device_index: 118, 
        };
        let mut buf = Vec::new();
        let add_event = Event::Added(playback);
        add_event.encode(&mut buf);
        let decode_event= Event::decode(&buf, 0);
        match decode_event {
            Event::Added(pb_decode) => {
                assert_eq!(pb_decode.index,123);
                assert_eq!(pb_decode.device_index,118);
                assert_eq!(pb_decode.mute,false);
                assert_eq!(&pb_decode.name,"Nhạc Hội");
                assert_eq!(&pb_decode.app_name,"mpv");
            },
            other => panic!("unexpected request variant: {:?}", other),
        }

        let playback = PlaybackStreamInfo{
            index: 123,
            mute: false,
            name: "Song".to_string(),
            vol: 0.34,
            app_name: "mpv".to_string(),
            device_index: 118, 
        };
        buf.clear();
        let add_event = Event::Updated(playback);
        add_event.encode(&mut buf);
        let decode_event= Event::decode(&buf, 0);
        match decode_event {
            Event::Updated(pb_decode) => {
                assert_eq!(pb_decode.index,123);
                assert_eq!(pb_decode.device_index,118);
                assert_eq!(pb_decode.mute,false);
                assert_eq!(&pb_decode.name,"Song");
                assert_eq!(&pb_decode.app_name,"mpv");
            },
            other => panic!("unexpected request variant: {:?}", other),
        }
        buf.clear();
        let add_event = Event::Removed(1444);
        add_event.encode(&mut buf);
        let decode_event= Event::decode(&buf, 0);
        match decode_event {
            Event::Removed(index) => {
                assert_eq!(index,1444);
            },
            other => panic!("unexpected request variant: {:?}", other),
        }

    }
}

#[derive(Debug,PartialEq)]
pub enum Request{
    GetPlaybacks,
    SetVolume(IndexPlaybackStream,f32),
    SetMute(IndexPlaybackStream),
    SetUnMute(IndexPlaybackStream),
    MovePlayback(IndexPlaybackStream,IndexDevice)
}