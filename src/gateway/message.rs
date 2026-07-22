
use crate::business::business;
use crate::{RequestId};
use super::output;



#[derive(Debug)]
pub enum Request{
    Output(output::Request),
}



pub struct GatewayRequest{
    pub request_id: RequestId,
    pub request: Request,
} 

impl GatewayRequest {
    pub (in crate::gateway) fn new(request_id: u64, request: Request) -> Self{
        Self { request_id, request }
    }
}

impl  From <GatewayRequest> for business::MailBox{
    fn from(gw_request: GatewayRequest) -> Self {
        business::MailBox::Gateway(gw_request)
    }
}