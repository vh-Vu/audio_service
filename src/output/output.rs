use crate::business::business::{self, Event::Output};
use super::runtime;
use crate::protocol::encode::Encode;
use libpulse_binding::volume::{ChannelVolumes, Volume};

pub type IndexDevice = u32;
pub const NO_DEVICE: IndexDevice = u32::MAX;

impl From<runtime::Event> for business::MailBox {
    fn from(event: runtime::Event) -> Self {
        business::MailBox::Event(
            Output(event)
        )
    }
}

impl Encode for IndexDevice{
    fn encode(&self,buf:&mut Vec<u8>) {
        buf.extend_from_slice(&self.to_be_bytes());
    }
}

#[derive(Debug)]
pub struct Device{
    pub name: String,
    pub index: IndexDevice,
    pub alias: String,
    pub mute: bool,
    pub volume: ChannelVolumes,
    pub base: Volume,
}


use libpulse_binding::context::introspect;
impl<'a> From<&'a introspect::SinkInfo<'a>> for Device {
    fn from(sink_info: &'a introspect::SinkInfo<'a>) -> Self {
        Device { 
            name: sink_info.name.as_ref().map(|cow| cow.to_string()).unwrap_or("".to_string()),
            index: sink_info.index,
            alias: sink_info.description.as_ref().map(|cow| cow.to_string()).unwrap_or("".to_string()),
            mute: sink_info.mute,
            volume: sink_info.volume,
            base: sink_info.base_volume,
        }
    }
}

use std::fmt;
impl fmt::Display for Device {
     fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Device {}\nName {}\nVolume:\n",self.index,self.alias)
    }
}