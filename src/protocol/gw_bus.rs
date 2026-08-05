use crate::output::output::{IndexDevice};
use crate::output;
use crate::output::protocol::{Event};
use crate::RequestId;
use super::encode::Encode;
use crate::gateway::gateway;
use crate::business::business;



#[derive(Debug)]
pub enum Request{
    Output(output::protocol::Request),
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

pub struct Reply{
    pub request_id: RequestId,
    pub response: Response,
}

#[derive(Debug)]
pub enum Response {
    GetOutputDevicesList(Vec<crate::output::protocol::DeviceInfo>),
    GetDefaultIndex(IndexDevice),
    OK,
    Error(String),
}

impl From<Reply> for gateway::MailBox{
    fn from(reply: Reply) -> Self {
        gateway::MailBox::Business(Message::Reply(reply))
    }
}


pub enum Message{
    Reply(Reply),
    Event(EventMessage)
}


pub enum EventMessage{
    OUTPUT(Event)
}

impl Encode for EventMessage{
    fn encode(&self,buf:&mut Vec<u8>) {
        match self {
            EventMessage::OUTPUT(event) => {
                event.encode(buf);
            }
        }
    }
}
