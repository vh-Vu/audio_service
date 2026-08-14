use libpulse_binding::volume::ChannelVolumes;

use super::output::{IndexDevice,Device};
use crate::protocol::bus_worker;
pub enum Event{
    REMOVED(IndexDevice),
    OUTPUT_CHANGED(Device),
    DEFAULT_CHANGED(String),
    ADDED(Device)
}


pub enum Request{
    SetDefault(String),
    SetMute(IndexDevice),
    SetUnmute(IndexDevice),
    SetVolume(IndexDevice,ChannelVolumes),
}


impl From<Request> for bus_worker::Request {
    fn from(req: Request) -> Self {
        bus_worker::Request::Output(req)
    }
}



