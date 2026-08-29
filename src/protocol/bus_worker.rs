
use crate::client::client::Client;
use crate::playback_stream::playback_stream::{IndexPlaybackStream, PlaybackStream};
use crate::worker::worker::{self};
use crate::business::business::{self};
use crate::output::output::{Device, IndexDevice};
use crate::{audio_backend::audio_backend, output, playback_stream};
use crate::RequestId;

pub enum InitRequest{
    GetOutputDevicesList,
    GetDefaultOutputDevice,
    GetPlaybackStreamList,
    GetClientsUsingOutputList,
}

impl From<InitRequest> for worker::MailBox  {
    fn from(req: InitRequest) -> Self {
        worker::MailBox::InitRequest(req)
    }
}

impl From<InitRequest> for audio_backend::MailBox  {
    fn from(req: InitRequest) -> Self {
        audio_backend::MailBox::InitRequest(req)
    }
}


pub enum InitResponse{
    DefaultOutputName(String),
    ListOutputDevices(Vec<Device>),
    ListClientUsingOutput(Vec<Client>),
    ListPlaybackStream(Vec<PlaybackStream>),
}
impl From<InitResponse> for business::MailBox{
    fn from(res: InitResponse) -> Self {
        business::MailBox::InitResponse(res)
    }
}



pub struct Reply{
    pub request_id: RequestId,
    pub appcept: bool,
}
impl Reply{
    pub fn new( request_id: RequestId, appcept: bool) -> Self{
        Self { request_id, appcept }
    }
}


impl From<Reply> for business::MailBox{
    fn from(rep: Reply) -> Self {
        business::MailBox::Reply(rep)
    }
}


pub struct BusinessRequest{
    pub request_id: RequestId,
    pub request: Request,
}

impl BusinessRequest{
    pub fn new(request_id: RequestId, request: Request) -> Self{
        Self { request_id, request }
    }
}
pub enum Request {
    Output(output::runtime::Request),
    Playback(playback_stream::runtime::Request),
}


impl From<BusinessRequest> for worker::MailBox{
    fn from(req: BusinessRequest) -> Self {
        worker::MailBox::Business(req)
    }
}

impl From<BusinessRequest> for audio_backend::MailBox{
    fn from(req: BusinessRequest) -> Self {
        audio_backend::MailBox::Business(req)
    }
}

pub enum MonitorRequest{
    SubscribeOutputs(Vec<(IndexDevice,String)>),
    SubscribePlaybacks(Vec<IndexPlaybackStream>),
    SubscribePlayback(IndexPlaybackStream),
    SubscribeOutput((IndexDevice,String)),
    UnSubscribeStream(u32),
    UnSubscribeStreams,
}

impl From<MonitorRequest> for audio_backend::MailBox{
    fn from(req: MonitorRequest) -> Self {
        audio_backend::MailBox::Monitor(req)
    }
}