use crate::business::business::{self, Event::Output};
use super::runtime;
use libpulse_binding::volume::{ChannelVolumes, Volume};

pub type IndexDevice = u32;

impl From<runtime::Event> for business::MailBox {
    fn from(event: runtime::Event) -> Self {
        business::MailBox::Event(
            Output(event)
        )
    }
}



pub struct DeviceInfo{
    pub name: String,
    pub index: IndexDevice,
    pub alias: String,
    pub mute: bool,
    pub volume: ChannelVolumes,
    pub base: Volume,
}

pub struct Changed{
    pub index: IndexDevice,
    pub mute: bool,
    pub volume: ChannelVolumes,
}

impl Changed {
    pub fn from(device_info: DeviceInfo) -> Self{
        Self{
            index: device_info.index,
            mute: device_info.mute,
            volume: device_info.volume
        }
    }
}

use libpulse_binding::context::introspect;
impl<'a> From<&'a introspect::SinkInfo<'a>> for DeviceInfo {
    fn from(sink_info: &'a introspect::SinkInfo<'a>) -> Self {
        DeviceInfo { 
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
impl fmt::Display for DeviceInfo {
     fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Device {}\nName {}\nVolume:\n",self.index,self.alias)
    }
}