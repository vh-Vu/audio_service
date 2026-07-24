
use std::hash::Hash;
use std::process::Output;
// use std::io::{Read, Write};         
use std::sync::mpsc::{Receiver, Sender};
use std::os::fd::RawFd;    
use crate::business::business::MailBox::Responce;
use crate::gateway::message::{GatewayRequest,Request};
use crate::gateway::output;
use crate::gateway::gateway;
use crate::RequestId;
use crate::gateway::output::Request::GetListDevices;
// use crate::worker::worker;
use crate::worker::worker::{InitRequest, InitResponse};
use crate::worker::worker;
use crate::worker::worker::{DeviceInfo,IndexDevice};
use colored::Colorize;
use nix::unistd::{write};
use serde_json::value; 
use std::collections::HashMap;
pub enum MailBox{
    Gateway(GatewayRequest),
    // WorkerRespone()//
    Responce,
    SystemEvent,
    InitResponse(InitResponse),
}

pub struct Business{
    worker: Sender<worker::MailBox>,
    receiver: Receiver<MailBox>,
    gateway: Sender<gateway::MailBox>,
    write_pipe: RawFd,
    default_output_device: String,
    out_devices: HashMap<IndexDevice,DeviceInfo>
}


impl Business{
    pub fn new(
        worker: Sender<worker::MailBox>,
        receiver: Receiver<MailBox>,
        gateway: Sender<gateway::MailBox>,
        write_pipe: RawFd,
    ) -> Self{
        Self{
            worker,
            receiver,
            gateway,
            write_pipe,
            default_output_device: String::new(),
            out_devices: HashMap::new(),
        }
    }


    pub fn run(&mut self){
        self.worker.send(worker::MailBox::InitRequest(InitRequest::GetDefaultOutputDevice));
        write(self.write_pipe,&[1]).ok();
        self.worker.send(worker::MailBox::InitRequest(InitRequest::GetOutputDevicesList));
        write(self.write_pipe,&[1]).ok();
        println!("Đã gọi init");

        while let Ok(message) = self.receiver.recv(){
            match message {
                MailBox::Gateway(gateway_request) => self.handle_gateway_message(gateway_request),
                MailBox::InitResponse(response ) => self.handle_init_response(response),
                _ => {},
            }
        }
    }


    fn handle_gateway_message(&mut self, gateway_request: GatewayRequest){
        let (request_id,gw_request) = (gateway_request.request_id,gateway_request.request);
        match gw_request {
            Request::Output(request) => self.handle_output_request(request_id,request),
        }
    }

    fn handle_init_response(&mut self, responce: InitResponse){
        match responce {
            InitResponse::DefaultOutputName(default_ouput_name) =>  self.default_output_device = default_ouput_name, //self.change_output_device(default_ouput_name),
            InitResponse::ListOutputDevices(list) => {
                for device in list{
                    self.out_devices.insert(device.index, device);
                }
            },
        }
    }

    fn change_output_device(&mut self, default_ouput_name: String){
        println!("{} {}","OUTPUT".cyan(),default_ouput_name);
    }

    fn handle_output_request(&mut self,request_id: RequestId, request: output::Request){
        match request {
            output::Request::GetListDevices => {
                let list = 
                    
                    self.out_devices.values()
                    
                    .map(|device|{
                        let base = device.base.0 as f32;
                        let avg_vol = device.volume.avg().0 as f32;
                        OutputDeviceInfomation{
                            index: device.index,
                            name: device.alias.clone(),
                            volume: avg_vol/base,
                            mute: device.mute,
                            default:  self.default_output_device == device.name
                        }
                    })
                    
                    .collect::<Vec<OutputDeviceInfomation>>();
                self.send_message_to_gateway(request_id, Response::GetOutputDevicesList(list));
            }
            _ => {}
        }
    } 

    fn send_message_to_gateway(&self,  request_id: RequestId, response: Response){
        self.gateway.send( gateway::MailBox::Business(GatewayReply{request_id,response})).ok();
    }
}


#[derive(Debug)]
pub struct OutputDeviceInfomation{
    pub index: IndexDevice,
    pub name: String,
    pub volume: f32,
    pub mute: bool,
    pub default: bool,
}


pub struct GatewayReply{
    pub request_id: RequestId,
    pub response: Response,
}

#[derive(Debug)]
pub enum Response {
    GetOutputDevicesList(Vec<OutputDeviceInfomation>)
}
