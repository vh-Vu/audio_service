
use std::process::Output;
// use std::io::{Read, Write};         
use std::sync::mpsc::{Receiver, Sender};    
use crate::gateway::message::{GatewayRequest,Request};
use crate::gateway::output;

use crate::gateway::gateway;
use crate::RequestId;
pub enum MailBox{
    Gateway(GatewayRequest),
}

pub struct Business{
    // sender: Sender<BusinessMailBox>,
    receiver: Receiver<MailBox>,
    gateway: Sender<gateway::MailBox>,
}


impl Business{
    pub fn new(
        // sender: Sender<BusinessMailBox>
        receiver: Receiver<MailBox>,
        gateway: Sender<gateway::MailBox>
    ) -> Self{
        Self{
            receiver,
            gateway,
        }
    }


    pub fn run(&mut self){
        while let Ok(message) = self.receiver.recv(){
            match message {
                MailBox::Gateway(gateway_request) => self.handle_gateway_message(gateway_request),
            }
        }
    }


    fn handle_gateway_message(&mut self, gateway_request: GatewayRequest){
        let (request_id,gw_request) = (gateway_request.request_id,gateway_request.request);
        match gw_request {
            Request::Output(request) => self.handle_output_request(request),
        }
    }

    fn handle_output_request(&mut self,request: output::Request){
        match request {
            output::Request::GetListDevices => {
                println!("Đã nhận được yêu cầu");
            }
            _ => {}
        }
    } 
}