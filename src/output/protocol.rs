use super::output::IndexDevice;
use crate::business;
use crate::protocol::encode::Encode;
use crate::protocol::decode::Decode;
use crate::protocol::opcode;
use crate::gateway::gateway::{self, BusinessMessage, EventMessage};
#[derive(Debug)]

pub enum Request{
    SetVolume(u32,u8),
    SetMute(u32),
    SetUnMute(u32),
    SetDefault(u32),
    GetListDevices,
}

#[derive(Debug,PartialEq)]

pub enum Event {
    ADDED(DeviceInfo),
    REMOVED(IndexDevice),
    UPDATED(DeviceInfo),
    DEFAULT_CHANGED(IndexDevice)
}

impl From<Event> for gateway::MailBox {
    fn from(event: Event) -> Self {
        gateway::MailBox::Business(
            BusinessMessage::Event(
            EventMessage::OUTPUT(
                event
            ))
        )
    }
}





impl Encode for Event{
    fn encode(&self,buf:&mut Vec<u8>) {
        match self {
            Event::ADDED(device_info) =>{
                buf.push(opcode::OUTPUT_ADDED);
                device_info.encode(buf);
            },
            Event::REMOVED(index) =>{
                buf.push(opcode::OUTPUT_REMOVED);
                buf.extend_from_slice(&index.to_be_bytes());
            },
            Event::DEFAULT_CHANGED(index) => {
                buf.push(opcode::OUTPUT_DEFAULT_CHANGED);
                buf.extend_from_slice(&index.to_be_bytes());
            },
            Event::UPDATED(device_info) =>{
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
                Event::ADDED( DeviceInfo::decode(buf,0))
            },
            opcode::OUTPUT_UPDATED => {
                Event::UPDATED( DeviceInfo::decode(buf,0))
            },
            opcode::OUTPUT_REMOVED => Event::REMOVED(
                u32::from_be_bytes(buf[1..5].try_into().unwrap())
            ),
            _ =>  Event::DEFAULT_CHANGED(
                u32::from_be_bytes(buf[1..5].try_into().unwrap())
            )
            // _ => {},
        }
    }
}
#[derive(Debug,PartialEq,Clone)]
pub struct DeviceInfo{
    pub index: IndexDevice,
    pub volume: f32,
    pub mute: bool,
    pub default: bool,
    pub name: String, 
}

impl Encode for DeviceInfo {
    fn encode(&self, buf: &mut Vec<u8>){
        buf.extend_from_slice(&self.index.to_be_bytes());
        buf.extend_from_slice(&self.volume.to_be_bytes());
        buf.push(self.mute as u8);
        buf.push(self.default as u8);
        buf.extend_from_slice(&(self.name.len() as u64).to_be_bytes());
        buf.extend_from_slice(self.name.as_bytes());
    }
}

impl Decode for DeviceInfo{
    fn decode(buf: &[u8],offset: usize) -> Self {
        let index = u32::from_be_bytes(buf[offset+1..offset+5].try_into().unwrap());
        let volume = f32::from_be_bytes(buf[offset+5..offset+9].try_into().unwrap());
        let mute = buf[offset+9] != 0;
        let default = buf[offset+10] != 0;

        let len = u64::from_be_bytes(buf[offset+11..offset+19].try_into().unwrap()) as usize;

        let name = String::from_utf8(buf[offset+19..offset+19 + len].to_vec()).unwrap();
        DeviceInfo {
            index,
            volume,
            mute,
            default,
            name,
        }
    }
}

// impl From<super::output::DeviceInfo> for DeviceInfo{
//     fn from(device: (super::output::DeviceInfo)) -> Self {
//          let base = device.base.0 as f32;
//         let avg_vol = device.volume.avg().0 as f32;
//         crate::output::protocol::DeviceInfo{
//             index: device.index,
//             mute: device.mute,
//             volume: avg_vol/base,
//             default: false,
//             name: device.alias.clone(),
//         }
//     }
// }

impl DeviceInfo {
    pub fn from(device: &super::output::DeviceInfo) -> Self{
        let base = device.base.0 as f32;
        let avg_vol = device.volume.avg().0 as f32;
        crate::output::protocol::DeviceInfo{
            index: device.index,
            mute: device.mute,
            volume: avg_vol/base,
            default: false,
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
            default: true,
            name: "MOONDROP Dawn Pro".into(),
        };
 
        let mut buf = Vec::new();
        let add = Event::ADDED(device.clone());
        add.encode(&mut buf);
        let add_dc = Event::decode(&buf,0); 
        assert_eq!(add, add_dc);
        println!("{:?}",buf);
        let dx = DeviceInfo::decode(&buf,0);
        println!("{:?}",dx);
        assert_eq!("MOONDROP Dawn Pro", dx.name.as_str());
        
    }
}