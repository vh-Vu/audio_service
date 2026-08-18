use super::playback_stream::IndexPlaybackStream;
use libpulse_binding::volume::ChannelVolumes;
use crate::protocol::bus_worker;

pub enum Request{
    SetMute(IndexPlaybackStream),
    SetUnMute(IndexPlaybackStream),
    SetVolume(IndexPlaybackStream,ChannelVolumes),
}


impl From<Request> for bus_worker::Request {
    fn from(req: Request) -> Self {
        bus_worker::Request::Playback(req)
    }
}

