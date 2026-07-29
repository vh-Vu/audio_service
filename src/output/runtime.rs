use libpulse_binding::volume::{ChannelVolumes, Volume};

use crate::{business::business, worker::worker};

use super::output::{IndexDevice,DeviceInfo,Changed};

pub enum Event{
    REMOVED(IndexDevice),
    OUTPUT_CHANGED(DeviceInfo),
    DEFAULT_CHANGED(String),
    ADDED(DeviceInfo)
}


pub enum Request{
    SET_DEFAULT(String),
    SET_MUTE(IndexDevice),
    SET_UNMUTE(IndexDevice),
}


impl From<Request> for worker::Request {
    fn from(req: Request) -> Self {
        worker::Request::Output(req)
        
    }
}

