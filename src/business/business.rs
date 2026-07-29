
// use std::io::{Read, Write};         
use std::sync::mpsc::{Receiver, Sender};
use std::os::fd::RawFd;    
use crate::business::business::Response::Error;
use crate::gateway::message::{GatewayRequest,Request};
use crate::gateway::gateway::{self, BusinessMessage, EventMessage};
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
        // Init
        self.send_message_to_worker(InitRequest::GetDefaultOutputDevice);
        self.send_message_to_worker(InitRequest::GetOutputDevicesList);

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

                self.gateway.send(output::protocol::Event::REMOVED(index).into());
            },
            Event::DEFAULT_CHANGED(name) => {
                let changed = name != self.default_output_device;
                if changed{
                    self.default_output_device = name;
                    let index_default_device = self.output_devices.values()
                        .find(|device|device.name == self.default_output_device)
                        .unwrap().index;
                    self.gateway.send(output::protocol::Event::DEFAULT_CHANGED(index_default_device).into());
                }
            },
            Event::OUTPUT_CHANGED(device_info) => {
                let index = device_info.index;
                let device = self.output_devices.get(&index).unwrap();
                let mute_change = device.mute != device_info.mute;
                let vol_change = {
                    let channels = device_info.volume.len() as usize;
                    let vol_per_channel = device_info.volume.get();
                    let vol_per_channel_s = device.volume.get();
                    let mut decision = false;
                    for i in 0..channels{
                        if vol_per_channel[i].0 != vol_per_channel_s[i].0{
                            decision =  true;
                            break;
                        }
                    }
                    decision
                };
                if vol_change || mute_change{
                    let device_i = output::protocol::DeviceInfo::from(&device_info);
                    self.output_devices.insert(index, device_info);
                    self.gateway.send(output::protocol::Event::UPDATED(device_i).into());

                }    
            },
            Event::ADDED(device_info) => {
                let index = device_info.index;
                let broadcast_device =  output::protocol::DeviceInfo::from(&device_info);
                self.output_devices.insert(index, device_info);
                self.gateway.send(output::protocol::Event::ADDED(broadcast_device).into()).ok();
            }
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
                        crate::output::protocol::DeviceInfo{
                            index: device.index,
                            mute: device.mute,
                            volume: avg_vol/base,
                            default:  self.default_output_device == device.name,
                            name: device.alias.clone(),
                        }
                    })
                    .collect::<Vec<crate::output::protocol::DeviceInfo>>();

                self.send_message_to_gateway(Reply{request_id,response: Response::GetOutputDevicesList(list)});

            },
            Request::SetDefault(index) => {
                if let Some(device) =  self.output_devices.get(&index){
                    let name = device.name.clone();
                    if name == self.default_output_device{
                        self.send_message_to_gateway(Reply{request_id,response: Response::OK});
                        return
                    }
                    self.send_message_to_worker(
                        worker::BusinessRequest{ 
                            request_id,
                            request:  output::runtime::Request::SET_DEFAULT(name).into()}
                    );
                    // if 
                }else{
                    self.send_message_to_gateway(Reply{request_id, response: Response::Error("Device doesn’t exist".to_string())})
                }
            },
            _ => {}
        };
    } 


    fn send_message_to_gateway<T>(&self, message: T) 
        where T: Into<gateway::MailBox>,{
        self.gateway.send(message.into()).ok();    
    }

    fn send_message_to_worker <T> (&self, req: T)
    where T: Into<worker::MailBox>,
    {
        self.worker.send(req.into()).ok();
        write(self.write_worker_pipe,&[1]).ok();

    }
}




pub struct Reply{
    pub request_id: RequestId,
    pub response: Response,
}

#[derive(Debug)]
pub enum Response {
    GetOutputDevicesList(Vec<crate::output::protocol::DeviceInfo>),
    OK,
    Error(String),
}

impl From<Reply> for gateway::MailBox{
    fn from(reply: Reply) -> Self {
        gateway::MailBox::Business(BusinessMessage::Reply(reply))
    }
}