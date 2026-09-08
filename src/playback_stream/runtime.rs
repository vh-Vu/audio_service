use super::playback_stream::IndexPlaybackStream;
use libpulse_binding::volume::ChannelVolumes;
use crate::{output::output::IndexDevice, protocol::bus_abe};

#[derive(Debug)]
pub enum Request{
    SetMute(IndexPlaybackStream),
    SetUnMute(IndexPlaybackStream),
    SetVolume(IndexPlaybackStream,ChannelVolumes),
    MovePlayback(IndexPlaybackStream,IndexDevice),
}


impl From<Request> for bus_abe::Request {
    fn from(req: Request) -> Self {
        bus_abe::Request::Playback(req)
    }
}

