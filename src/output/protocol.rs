use super::output::IndexDevice;
use crate::protocol::encode::Encode;
use crate::protocol::decode::Decode;
use crate::protocol::opcode;
use crate::gateway::gateway::{self};
use crate::protocol::gw_bus::{EventMessage,Message};
#[derive(Debug,PartialEq)]

pub enum Request{
    SetVolume(IndexDevice,f32),
    SetMute(IndexDevice),
    SetUnMute(IndexDevice),
    SetDefault(IndexDevice),
    GetListDevices,
    GetDefaultIndex,
}

#[derive(Debug,PartialEq)]

pub enum Event {
    Added(DeviceInfo),
    Removed(IndexDevice),
    Updated(DeviceInfo),
    DefaultChanged(IndexDevice)
}

impl From<Event> for gateway::MailBox {
    fn from(event: Event) -> Self {
        gateway::MailBox::Business(
            Message::Event(
            EventMessage::Ouput(
                event
            ))
        )
    }
}





impl Encode for Event{
    fn encode(&self,buf:&mut Vec<u8>) {
        match self {
            Event::Added(device_info) =>{
                buf.push(opcode::OUTPUT_ADDED);
                device_info.encode(buf);
            },
            Event::Removed(index) =>{
                buf.push(opcode::OUTPUT_REMOVED);
                buf.extend_from_slice(&index.to_be_bytes());
            },
            Event::DefaultChanged(index) => {
                buf.push(opcode::OUTPUT_DEFAULT_CHANGED);
                buf.extend(index.to_be_bytes());
            },
            Event::Updated(device_info) =>{
                buf.push(opcode::OUTPUT_UPDATED);
                device_info.encode(buf);
            }
        }
    }
}


impl Decode for Event{
    fn decode(buf: &[u8], offset: usize) -> Self{
        match buf[0]{
            opcode::OUTPUT_ADDED => {
                Event::Added( DeviceInfo::decode(buf,offset))
            },
            opcode::OUTPUT_UPDATED => {
                Event::Updated( DeviceInfo::decode(buf,offset))
            },
            opcode::OUTPUT_REMOVED => Event::Removed(
                u32::from_be_bytes(buf[1..5].try_into().unwrap())
            ),
            _ =>  Event::DefaultChanged(
                u32::from_be_bytes(buf[1..5].try_into().unwrap())
            )
        }
    }
}
#[derive(Debug,PartialEq,Clone)]
pub struct DeviceInfo{
    pub index: IndexDevice,
    pub volume: f32,
    pub mute: bool,
    pub name: String, 
}

impl Encode for DeviceInfo {
    fn encode(&self, buf: &mut Vec<u8>){
        self.index.encode(buf);
        buf.extend_from_slice(&self.volume.to_be_bytes());
        buf.push(self.mute as u8);
        buf.extend_from_slice(&(self.name.len() as u16).to_be_bytes());
        buf.extend_from_slice(self.name.as_bytes());
    }
}

impl Decode for DeviceInfo{
    fn decode(buf: &[u8],offset: usize) -> Self {
        let index = u32::from_be_bytes(buf[offset..offset+4].try_into().unwrap());
        let volume = f32::from_be_bytes(buf[offset+4..offset+8].try_into().unwrap());
        let mute = buf[offset+8] != 0;
        let len = u16::from_be_bytes(buf[offset+9..offset+11].try_into().unwrap()) as usize;

        let name = String::from_utf8(buf[offset+11..offset+11 + len].to_vec()).unwrap();
        DeviceInfo {
            index,
            volume,
            mute,
            name,
        }
    }
}


impl DeviceInfo {
    pub fn from(device: &super::output::Device) -> Self{
        let base = device.base.0 as f32;
        let avg_vol = device.volume.avg().0 as f32;
        crate::output::protocol::DeviceInfo{
            index: device.index,
            mute: device.mute,
            volume: avg_vol/base,
            name: device.alias.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_device() {
        let device = DeviceInfo {
            index: 66,
            volume: 0.35,
            mute: false,
            name: "MOONDROP Dawn Pro".into(),
        };
        let mut buf = Vec::new();
        device.encode(&mut buf);
        let device_decode:DeviceInfo = DeviceInfo::decode(&mut buf, 0);
        assert_eq!(66, device_decode.index);
        assert_eq!(0.35_f32,device_decode.volume);
        assert_eq!(false,device_decode.mute);
        assert_eq!("MOONDROP Dawn Pro",&device_decode.name);        
    }
}