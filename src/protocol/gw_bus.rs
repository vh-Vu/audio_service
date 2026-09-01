use crate::output::output::{IndexDevice};
use crate::protocol::opcode;
use crate::{output, playback_stream};
use crate::output::protocol::{Event};
use crate::RequestId;
use crate::playback_stream::protocol::PlaybackStreamInfo;
use super::encode::Encode;
use crate::gateway::gateway;
use crate::business::business;



#[derive(Debug,PartialEq)]
pub enum Request{
    Output(output::protocol::Request),
    Playback(playback_stream::protocol::Request),
    RecordStream(bool),
}



pub struct GatewayRequest{
    pub request_id: RequestId,
    pub request: Request,
} 

impl GatewayRequest {
    pub fn new(request_id: u64, request: Request) -> Self{
        Self { request_id, request }
    }
}

impl  From <GatewayRequest> for business::MailBox{
    fn from(gw_request: GatewayRequest) -> Self {
        business::MailBox::Request(gw_request)
    }
}

#[derive(Debug)]
pub struct Reply{
    pub request_id: RequestId,
    pub response: Response,
}

#[derive(Debug)]
pub enum Response {
    GetOutputDevicesList(Vec<crate::output::protocol::DeviceInfo>),
    GetPlaybackList(Vec<PlaybackStreamInfo>),
    GetDefaultIndex(IndexDevice),
    OK,
    Error(String),
}

impl From<Reply> for gateway::MailBox{
    fn from(reply: Reply) -> Self {
        gateway::MailBox::Business(Message::Reply(reply))
    }
}

#[derive(Debug)]
pub enum Message{
    Reply(Reply),
    Event(EventMessage)
}

#[derive(Debug)]
pub enum EventMessage{
    Ouput(Event),
    Playback(playback_stream::protocol::Event),
    VU(u8,u32,f32),
}

impl Encode for EventMessage{
    fn encode(&self,buf:&mut Vec<u8>) {
        match self {
            EventMessage::Ouput(event) => {
                event.encode(buf);
            }
            EventMessage::Playback(event) => {event.encode(buf);}
            EventMessage::VU(type_stream,index_stream ,peak_vol ) => {
                buf.push(opcode::STREAM_VU_UPDATED);
                buf.push(*type_stream);
                buf.extend_from_slice(&(*index_stream).to_be_bytes());
                buf.extend_from_slice(&(*peak_vol).to_be_bytes());
            }
        }
    }
}


impl From<EventMessage> for gateway::MailBox{
    fn from(event: EventMessage) -> Self {
        gateway::MailBox::Business(Message::Event(event))
    }
}