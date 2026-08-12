
use std::sync::mpsc::{Receiver, Sender};
use std::os::fd::RawFd;    
use crate::gateway::gateway::{self};
use crate::playback_stream::playback_stream::{self,IndexPlaybackStream,PlaybackStream};
use crate::playback_stream::protocol::PlaybackStreamInfo;
use crate::{RequestId};
use crate::worker::worker;
use crate::output::output::{DeviceInfo,IndexDevice};
use nix::unistd::{write};
use std::collections::HashMap;
use crate::output;
use libpulse_sys::volume::pa_cvolume;
use crate::protocol::bus_worker::{self,InitRequest,InitResponse};
use crate::protocol::gw_bus::*;
use crate::client::client::{self, IndexClient,Client};
pub enum MailBox{
    Request(GatewayRequest),
    Reply(bus_worker::Reply),
    Event(Event),
    InitResponse(InitResponse),
}

pub enum Event{
    Output(output::runtime::Event),
    Client(client::Event),
    PlaybackStream(playback_stream::Event),
}

pub struct Business{
    worker: Sender<worker::MailBox>,
    receiver: Receiver<MailBox>,
    gateway: Sender<gateway::MailBox>,
    write_worker_pipe: RawFd,
    default_output_device: String,
    output_devices: HashMap<IndexDevice,DeviceInfo>,
    default_output_device_index: IndexDevice,
    clients: HashMap<IndexClient,Client>,
    pub playbacks: HashMap<IndexPlaybackStream,PlaybackStream>,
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
            clients: HashMap::new(),
            playbacks: HashMap::new(),
        }
    }


    pub fn run(&mut self){
        // Init
        self.send_message_to_worker(InitRequest::GetDefaultOutputDevice);
        self.send_message_to_worker(InitRequest::GetOutputDevicesList);
        self.send_message_to_worker(InitRequest::GetPlaybackStreamList);
        self.send_message_to_worker(InitRequest::GetClientsUsingOutputList);

        while let Ok(message) = self.receiver.recv(){
            match message {
                MailBox::Request(gateway_request) => self.handle_gateway_message(gateway_request),
                MailBox::InitResponse(response ) => self.handle_init_response(response),
                MailBox::Event(event) => self.handle_event(event),
                MailBox::Reply(reply) => self.handle_output_reply(reply),
            }
        }
    }

    fn handle_output_reply(&self, output_reply: bus_worker::Reply){
        let accept = output_reply.appcept;
        self.send_message_to_gateway(Reply{request_id: output_reply.request_id, response: if accept {Response::OK} else {Response::Error("Cannot exc".to_string())}});
    }
    fn handle_gateway_message(&mut self, gateway_request: GatewayRequest){
        let (request_id,gw_request) = (gateway_request.request_id,gateway_request.request);
        match gw_request {
            Request::Output(request) => self.handle_output_request(request_id,request),
            Request::Playback(request) => self.handle_playback_request(request_id,request),
        }
    }

    fn handle_playback_request(&mut self, request_id: RequestId, request: crate::playback_stream::protocol::Request) {
        type Request = crate::playback_stream::protocol::Request;
        match request {
            Request::GetPlaybacks => {

                let list: Vec<PlaybackStreamInfo> = self.playbacks.values().map(|playback_stream|{
                    let app_name = if let Some (client) = self.clients.get(&playback_stream.client){client.name.clone()} else{"".to_string()};
                    PlaybackStreamInfo::from(playback_stream,app_name)
                }).collect();
                self.send_message_to_gateway(Reply{request_id,response: Response::GetPlaybackList(list)});
            }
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
            InitResponse::ListClientUsingOutput(list) => {
                for client in list{
                    self.clients.insert(client.index,client);
                }
            }
            InitResponse::ListPlaybackStream(list) => {
                for playback in list{
                    self.playbacks.insert(playback.index,playback);
                }

            }
        }
    }


    fn handle_event(&mut self, event: Event){
        match event{
            Event::Output(output_event) => self.handle_output_event(output_event),
            Event::Client(client_event) => self.handle_client_event(client_event),
            Event::PlaybackStream(playback_stream_event) =>  self.handle_playback_stream_event(playback_stream_event),
        }
    }

    fn handle_playback_stream_event(&mut self, event: playback_stream::Event){
        match event{
            playback_stream::Event::Added(pblist) => {
                for playback in pblist{
                    let app_name = if let Some (client) = self.clients.get(&playback.client){client.name.clone()} else{"".to_string()};
                    let playback_info = PlaybackStreamInfo::from(&playback, app_name);
                    self.send_message_to_gateway(crate::playback_stream::protocol::Event::Added(playback_info));
                    self.playbacks.insert(playback.index, playback);
                }
            },
            playback_stream::Event::Remove(index) => {
                self.send_message_to_gateway(crate::playback_stream::protocol::Event::Removed(index));
                self.playbacks.remove(&index);

            },
            playback_stream::Event::Update(pblist) => {
                for playback in pblist{
                    let index = playback.index;
                    let playback_state: &PlaybackStream = self.playbacks.get(&index).unwrap();
                    let vol_change = {
                        let channels = playback.volume.len() as usize;
                        let vol_per_channel = playback.volume.get();
                        let vol_per_channel_s = playback_state.volume.get();
                        let mut decision = false;
                        for i in 0..channels{
                            if vol_per_channel[i].0 != vol_per_channel_s[i].0{
                                decision =  true;
                                break;
                            }
                        }
                        decision
                    };
                    if playback_state.mute != playback.mute || playback_state.sink != playback.sink || vol_change || playback.name != playback_state.name{
                        let app_name = if let Some (client) = self.clients.get(&playback.client){client.name.clone()} else{"".to_string()};
                        let playback_info = PlaybackStreamInfo::from(&playback, app_name);
                        self.send_message_to_gateway(crate::playback_stream::protocol::Event::Updated(playback_info));
                        self.playbacks.insert(index, playback);
                    }
                }
            }
        }
    }

    fn handle_client_event(&mut self, event: client::Event){
        match event {
            client::Event::Added(clients) => {
                for client in clients{
                    self.clients.insert(client.index, client);
                }
            },
            client::Event::Remove(index) => {
                self.clients.remove(&index);},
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
                    let device_info_message = output::protocol::DeviceInfo::from(&device_info);
                    self.output_devices.insert(index, device_info);
                    self.send_message_to_gateway(output::protocol::Event::UPDATED(device_info_message));
                }    
            },
            Event::ADDED(device_info) => {
                let index = device_info.index;
                let broadcast_device =  output::protocol::DeviceInfo::from(&device_info);
                self.output_devices.insert(index, device_info);
                self.send_message_to_gateway(output::protocol::Event::ADDED(broadcast_device));
            }
        }
    }


    fn handle_output_request(&mut self,request_id: RequestId, request: output::protocol::Request){
        type Request = output::protocol::Request;
        type BusinessRequest = bus_worker::BusinessRequest;
        let reply_ok = |request_id|  self.send_message_to_gateway(Reply{request_id,response: Response::OK});
        let reply_device_doesnt_exist = |request_id|  self.send_message_to_gateway(Reply{request_id,response: Response::Error("Device doesn’t exist".to_string())});
        let transport_request = |request_id, request| self.send_message_to_worker( BusinessRequest::new(request_id,request));

        match request {
            Request::GetDefaultIndex => self.send_message_to_gateway(Reply{request_id,response: Response::GetDefaultIndex(self.default_output_device_index.clone())}),
            Request::GetListDevices => {
                let list = 
                    self.output_devices
                        .values()
                        .map(|device| output::protocol::DeviceInfo::from(device))
                        .collect::<Vec<output::protocol::DeviceInfo>>();

                self.send_message_to_gateway(Reply{request_id,response: Response::GetOutputDevicesList(list)});

            },
            Request::SetDefault(index) => {
                if let Some(device) =  self.output_devices.get(&index){
                    let name = device.name.clone();
                    if name == self.default_output_device{
                        reply_ok(request_id);
                        return
                    }

                    transport_request(request_id,output::runtime::Request::SetDefault(name).into());
                    return
                }
                reply_device_doesnt_exist(request_id);
            },
            Request::SetMute(index) =>{
                if let Some(device) =  self.output_devices.get(&index){
                    if device.mute{ 
                        reply_ok(request_id);
                        return;
                    }

                    transport_request(request_id,output::runtime::Request::SetMute(index).into());
                    return;
                }
                reply_device_doesnt_exist(request_id);                
            },
            Request::SetUnMute(index) => {
                if let Some(device) =  self.output_devices.get(&index){
                    if !device.mute{
                        reply_ok(request_id);
                        return;
                    }

                    transport_request(request_id,output::runtime::Request::SetUnmute(index).into());
                    return
                }

                reply_device_doesnt_exist(request_id)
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
                    let mut is_vol_change = false;
                    for channel in 0.. len{
                        let val_vol = (vol*base) as u32;
                        pa_volume.values[channel] = val_vol;
                        if val_vol != vol_channel[channel].0{
                            is_vol_change = true;
                        } 
                    }

                    if is_vol_change{
                        transport_request(request_id,output::runtime::Request::SetVolume(index,pa_volume.into()).into())
                    }else{
                        reply_ok(request_id);
                    }
                    return   
                }
                reply_device_doesnt_exist(request_id)
            },
           
        };
    } 


    fn send_message_to_gateway<T>(&self, message: T) 
        where T: Into<gateway::MailBox>,{
        let _ = self.gateway.send(message.into());    
    }

    fn send_message_to_worker <T> (&self, req: T)
    where T: Into<worker::MailBox>,
    {
        let _ =  self.worker.send(req.into());
        let _ = write(self.write_worker_pipe,&[1]);
    }
}



