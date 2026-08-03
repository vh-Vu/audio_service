
use std::sync::mpsc::{Receiver, Sender};
use std::os::fd::RawFd;    
use crate::gateway::message::{GatewayRequest,Request};
use crate::gateway::gateway::{self, BusinessMessage};
use crate::RequestId;
use crate::worker::worker::InitResponse;
use crate::worker::worker;
use crate::output::output::{DeviceInfo,IndexDevice};
use nix::unistd::{write};
use std::collections::HashMap;
use crate::output;
use libpulse_sys::volume::pa_cvolume;
pub enum MailBox{
    Request(GatewayRequest),
    Reply(worker::Reply),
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
    output_devices: HashMap<IndexDevice,DeviceInfo>,
    default_output_device_index: IndexDevice,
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
            default_output_device_index: 0,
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
                MailBox::Reply(reply) => self.handle_output_reply(reply),
            }
        }
    }

    fn handle_output_reply(&self, output_reply: worker::Reply){
        let accept = output_reply.appcept;
        self.send_message_to_gateway(Reply{request_id: output_reply.request_id, response: if accept {Response::OK} else {Response::Error("Unknow Error".to_string())}});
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
                    if device.name == self.default_output_device {
                        self.default_output_device_index = device.index;
                    }
                    self.output_devices.insert(device.index, device);
                }
            },
        }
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

                self.send_message_to_gateway(output::protocol::Event::REMOVED(index));

            },
            Event::DEFAULT_CHANGED(name) => {
                let changed = name != self.default_output_device;
                if changed{
                    self.default_output_device = name;
                    let index_default_device = self.output_devices.values()
                        .find(|device|device.name == self.default_output_device)
                        .unwrap().index;
                    self.default_output_device_index = index_default_device;
                    self.send_message_to_gateway(output::protocol::Event::DEFAULT_CHANGED(index_default_device));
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
                    let mut device_i = output::protocol::DeviceInfo::from(&device_info);
                    self.output_devices.insert(index, device_info);
                    // self.send_message_to_gateway(output::protocol::Event::DEFAULT_CHANGED(index_default_device));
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
            Request::SetMute(index) =>{
                if let Some(device) =  self.output_devices.get(&index){
                    if device.mute{
                        self.send_message_to_gateway(Reply{request_id,response: Response::OK});
                    }
                    self.send_message_to_worker(
                        worker::BusinessRequest{ 
                            request_id,
                            request:  output::runtime::Request::SET_MUTE(index).into()}
                    );
                }
                else{
                    self.send_message_to_gateway(Reply{request_id, response: Response::Error("Device doesn’t exist".to_string())})
                }
                
            },
            Request::SetUnMute(index) =>{
                if let Some(device) =  self.output_devices.get(&index){
                    if !device.mute{
                        self.send_message_to_gateway(Reply{request_id,response: Response::OK});
                    }
                    self.send_message_to_worker(
                        worker::BusinessRequest{ 
                            request_id,
                            request:  output::runtime::Request::SetUnmute(index).into()}
                    );
                }
                else{
                    self.send_message_to_gateway(Reply{request_id, response: Response::Error("Device doesn’t exist".to_string())})
                }
                
            },

            Request::SetVolume(index,vol ) =>{
                if let Some(device) =  self.output_devices.get(&index){
                    let base = device.base.0 as f32;
                    let len = device.volume.len() as usize;
                    let mut pa_volume = pa_cvolume{
                        channels: device.volume.len(),
                        values: [0; libpulse_sys::sample::PA_CHANNELS_MAX as usize],
                    };
                        
                    let vol_channel = device.volume.get();
                    let mut vol_change = false;
                    for channel in 0.. len{
                        let val_vol = (vol*base) as u32;
                        pa_volume.values[channel] = val_vol;
                        if val_vol != vol_channel[channel].0{
                            vol_change = true;
                        } 
                    }

                    if vol_change{
                        self.send_message_to_worker(
                            worker::BusinessRequest{
                                request_id,
                                request:  output::runtime::Request::SetVolume(index,pa_volume.into()).into()
                            }
                        );
                    }else{
                        self.send_message_to_gateway(Reply{request_id,response: Response::OK});
                    }   
                }
                else{
                    self.send_message_to_gateway(Reply{request_id, response: Response::Error("Device doesn’t exist".to_string())})
                }
            },
            Request::GetDefaultIndex => {
                self.send_message_to_gateway(Reply{request_id,response: Response::GetDefaultIndex(self.default_output_device_index.clone())});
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
    GetDefaultIndex(IndexDevice),
    OK,
    Error(String),
}

impl From<Reply> for gateway::MailBox{
    fn from(reply: Reply) -> Self {
        gateway::MailBox::Business(BusinessMessage::Reply(reply))
    }
}