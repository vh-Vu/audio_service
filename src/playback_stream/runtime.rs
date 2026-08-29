use super::playback_stream::IndexPlaybackStream;
use libpulse_binding::volume::ChannelVolumes;
use crate::{output::output::IndexDevice, protocol::bus_worker};

pub enum Request{
    SetMute(IndexPlaybackStream),
    SetUnMute(IndexPlaybackStream),
    SetVolume(IndexPlaybackStream,ChannelVolumes),
    MovePlayback(IndexPlaybackStream,IndexDevice),
}


impl From<Request> for bus_worker::Request {
    fn from(req: Request) -> Self {
        bus_worker::Request::Playback(req)
    }
}

