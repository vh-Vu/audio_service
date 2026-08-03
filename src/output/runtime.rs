use libpulse_binding::volume::ChannelVolumes;

// use crate::RequestId;
use crate::worker::worker;

use super::output::{IndexDevice,DeviceInfo};

pub enum Event{
    REMOVED(IndexDevice),
    OUTPUT_CHANGED(DeviceInfo),
    DEFAULT_CHANGED(String),
    ADDED(DeviceInfo)
}


pub enum Request{
    SET_DEFAULT(String),
    SET_MUTE(IndexDevice),
    SetUnmute(IndexDevice),
    SetVolume(IndexDevice,ChannelVolumes),
}


impl From<Request> for worker::Request {
    fn from(req: Request) -> Self {
        worker::Request::Output(req)
        
    }
}



