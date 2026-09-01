use libpulse_binding::volume::ChannelVolumes;

use super::output::{IndexDevice,Device};
use crate::protocol::bus_abe;
pub enum Event{
    Removed(IndexDevice),
    OutputChanged(Device),
    DefaultChanged(String),
    Added(Device)
}


pub enum Request{
    SetDefault(String),
    SetMute(IndexDevice),
    SetUnmute(IndexDevice),
    SetVolume(IndexDevice,ChannelVolumes),
}


impl From<Request> for bus_abe::Request {
    fn from(req: Request) -> Self {
        bus_abe::Request::Output(req)
    }
}



