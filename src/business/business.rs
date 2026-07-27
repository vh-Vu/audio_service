
// use std::io::{Read, Write};         
use std::sync::mpsc::{Receiver, Sender};
use std::os::fd::RawFd;    
use crate::gateway::message::{GatewayRequest,Request};
use crate::gateway::gateway;
use crate::RequestId;
use crate::worker::worker::InitResponse;
use crate::worker::worker;
use crate::output::output::{DeviceInfo,IndexDevice};
use colored::Colorize;
use nix::unistd::{write};
use std::collections::HashMap;
use crate::output;
pub enum MailBox{
    Request(GatewayRequest),
    Reply,
    Event(Event),
    InitResponse(InitResponse),
}

pub enum Event{
    Output(output::runtime::Event)
}

pub struct Business{
    worker: Sender<worker::MailBox>,
    receiver: Receiver<MailBox>,
    gateway: Sender<gateway::MailBox>,
    write_worker_pipe: RawFd,
    default_output_device: String,
    output_devices: HashMap<IndexDevice,DeviceInfo>
}

pub enum InitRequest{
    GetOutputDevicesList,
    GetDefaultOutputDevice,
}

impl From<InitRequest> for worker::MailBox  {
    fn from(req: InitRequest) -> Self {
        worker::MailBox::InitRequest(req)
    }
}

impl Business{
    pub fn new(
        worker: Sender<worker::MailBox>,
        receiver: Receiver<MailBox>,
        gateway: Sender<gateway::MailBox>,
        write_worker_pipe: RawFd,
    ) -> Self{
        Self{
            worker,
            receiver,
            gateway,
            write_worker_pipe,
            default_output_device: String::new(),
            output_devices: HashMap::new(),
        }
    }


    pub fn run(&mut self){
        self.send_message_to_worker(InitRequest::GetDefaultOutputDevice);
        self.send_message_to_worker(InitRequest::GetOutputDevicesList);

        println!("Đã gọi init");

        while let Ok(message) = self.receiver.recv(){
            match message {
                MailBox::Request(gateway_request) => self.handle_gateway_message(gateway_request),
                MailBox::InitResponse(response ) => self.handle_init_response(response),
                MailBox::Event(event) => self.handle_event(event),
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
            InitResponse::DefaultOutputName(default_ouput_name) =>  self.default_output_device = default_ouput_name,
            InitResponse::ListOutputDevices(list) => {
                for device in list{
                    self.output_devices.insert(device.index, device);
                }
            },
        }
    }

    fn change_output_device(&mut self, default_ouput_name: String){
        println!("{} {}","OUTPUT".cyan(),default_ouput_name);
    }

    fn handle_event(&mut self, event: Event){
        match event{
            Event::Output(output_event) => self.handle_output_event(output_event),
        }
    }


    fn handle_output_event(&mut self, output_event: output::runtime::Event){
        type Event = output::runtime::Event;
        match output_event{
            Event::REMOVED(index) => {
                self.output_devices.remove(&index);

            },
            Event::DEFAULT_CHANGED(name) => {
                let same = name == self.default_output_device;
                if !same{
                    self.default_output_device = name;
                    // self.send_message_to_gateway(request_id, response);
                }
            },

            _ => {},
        }
    }

    fn handle_output_request(&mut self,request_id: RequestId, request: output::protocol::Request){
        type Request = output::protocol::Request;
        match request {
            Request::GetListDevices => {
                let list = 
                    
                    self.output_devices.values()
                    
                    .map(|device|{
                        let base = device.base.0 as f32;
                        let avg_vol = device.volume.avg().0 as f32;
                        OutputDeviceInfomation{
                            index: device.index,
                            mute: device.mute,
                            volume: avg_vol/base,
                            default:  self.default_output_device == device.name,
                            name_length: device.alias.len(),
                            name: device.alias.clone(),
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

    fn send_message_to_worker <T> (&self, req: T)
    where T: Into<worker::MailBox>,
    {
        self.worker.send(req.into()).ok();
        write(self.write_worker_pipe,&[1]).ok();

    }
}


#[derive(Debug)]
pub struct OutputDeviceInfomation{
    index: IndexDevice,
    mute: bool,
    volume: f32,
    default: bool,
    name_length: usize,
    name: String, 
}


pub struct GatewayReply{
    pub request_id: RequestId,
    pub response: Response,
}

#[derive(Debug)]
pub enum Response {
    GetOutputDevicesList(Vec<OutputDeviceInfomation>)
}
