
use std::sync::mpsc::{Receiver, Sender};
use std::os::fd::RawFd;    
use crate::business::output::OutputBus;
use crate::gateway::gateway::{self};
use crate::playback_stream::playback_stream::{self,IndexPlaybackStream,PlaybackStream};
use crate::playback_stream::protocol::PlaybackStreamInfo;
use crate::{RequestId, audio_backend::audio_backend};
use crate::output::output::{Device,IndexDevice};
use nix::unistd::{write};
use std::collections::HashMap;
use crate::output;
use crate::protocol::bus_worker::{self,InitRequest,InitResponse, MonitorRequest};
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
    VU(u8,u32,f32),
}

pub struct Business{
    // worker: Sender<worker::MailBox>,
    // write_worker_pipe: RawFd,
    audio_backend: Sender<audio_backend::MailBox>,
    write_audio_backend_pipe: RawFd,
    receiver: Receiver<MailBox>,
    gateway: Sender<gateway::MailBox>,
    // pub output_devices: HashMap<IndexDevice,Device>,
    clients: HashMap<IndexClient,Client>,
    pub playbacks: HashMap<IndexPlaybackStream,PlaybackStream>,
    pub output: OutputBus,
    pub subscribe_stream: bool,
}

pub const BUS_REQUEST: RequestId = u64::MAX;

impl Business{
    pub fn new(
        // worker: Sender<worker::MailBox>,
        receiver: Receiver<MailBox>,
        gateway: Sender<gateway::MailBox>,
        // write_worker_pipe: RawFd,
        audio_backend: Sender<audio_backend::MailBox>,
        write_audio_backend_pipe: RawFd,
    ) -> Self{
        Self{
            // worker,
            receiver,
            gateway,
            // write_worker_pipe,
            // output_devices: HashMap::new(),
            clients: HashMap::new(),
            playbacks: HashMap::new(),
            output: OutputBus::default(),
            audio_backend,
            write_audio_backend_pipe,
            subscribe_stream: false,
        }
    }


    pub fn run(&mut self){
        // Init
        // self.send_message_to_worker(InitRequest::GetOutputDevicesList);
        // self.send_message_to_worker(InitRequest::GetDefaultOutputDevice);
        // self.send_message_to_worker(InitRequest::GetPlaybackStreamList);
        // self.send_message_to_worker(InitRequest::GetClientsUsingOutputList);

        self.send_message_to_audio_backend(InitRequest::GetOutputDevicesList);
        self.send_message_to_audio_backend(InitRequest::GetDefaultOutputDevice);
        self.send_message_to_audio_backend(InitRequest::GetPlaybackStreamList);
        self.send_message_to_audio_backend(InitRequest::GetClientsUsingOutputList);

        while let Ok(message) = self.receiver.recv(){
            match message {
                MailBox::Request(gateway_request) => self.handle_gateway_message(gateway_request),
                MailBox::InitResponse(response ) => self.handle_init_response(response),
                MailBox::Event(event) => self.handle_event(event),
                MailBox::Reply(reply) => self.handle_reply(reply),
            }
        }
    }

    fn handle_reply(&self, output_reply: bus_worker::Reply){
        let accept = output_reply.appcept;
        if output_reply.request_id != BUS_REQUEST{
            self.send_message_to_gateway(Reply{request_id: output_reply.request_id, response: if accept {Response::OK} else {Response::Error("Cannot exc".to_string())}});
        }
    }
    fn handle_gateway_message(&mut self, gateway_request: GatewayRequest){
        let (request_id,gw_request) = (gateway_request.request_id,gateway_request.request);
        match gw_request {
            Request::Output(request) => self.handle_output_request(request_id,request),
            Request::Playback(request) => self.handle_playback_request(request_id,request),
            Request::RecordStream(req) =>  self.handle_record_stream_request(req),
        }
    }
    
    fn handle_record_stream_request(&mut self, req: bool){
        self.subscribe_stream = req;
        if req{
            let list_outputs = self.output.get_list_outputs();
            self.send_message_to_audio_backend(MonitorRequest::SubscribeOutputs(list_outputs));
            let list_playbacks = self.playbacks.values().map(|playback| playback.index).collect();
            self.send_message_to_audio_backend(MonitorRequest::SubscribePlaybacks(list_playbacks));
        }else{
            self.send_message_to_audio_backend(MonitorRequest::UnSubscribeStreams);
        }
    }
    fn handle_playback_request(&mut self, request_id: RequestId, request: crate::playback_stream::protocol::Request) {
        type Request = crate::playback_stream::protocol::Request;
        type BusinessRequest = bus_worker::BusinessRequest;

        let reply_ok = |request_id|  self.send_message_to_gateway(Reply{request_id,response: Response::OK});
        let reply_playback_doesnt_exist = |request_id|  self.send_message_to_gateway(Reply{request_id,response: Response::Error("Playback doesn’t exist".to_string())});
        // let transport_request = |request_id, request| self.send_message_to_worker( BusinessRequest::new(request_id,request));

        let transport_request = |request_id, request| self.send_message_to_audio_backend( BusinessRequest::new(request_id,request));

        match request {
            Request::GetPlaybacks => {

                let list: Vec<PlaybackStreamInfo> = self.playbacks.values().map(|playback_stream|{
                    let app_name = if let Some (client) = self.clients.get(&playback_stream.client){client.name.clone()} else{"".to_string()};
                    PlaybackStreamInfo::from(playback_stream,app_name)
                }).collect();
                self.send_message_to_gateway(Reply{request_id,response: Response::GetPlaybackList(list)});
            },
            Request::SetMute(index) => {
                if let Some(pb) = self.playbacks.get(&index){
                    if pb.mute {
                        reply_ok(request_id)
                    }else{
                        transport_request(request_id,crate::playback_stream::runtime::Request::SetMute(index).into());
                    }
                }
                else{
                    reply_playback_doesnt_exist(request_id);
                }
            },
            Request::SetUnMute(index) => {
                if let Some(pb) = self.playbacks.get(&index){
                    if !pb.mute {
                        reply_ok(request_id)
                    }else{
                        transport_request(request_id,crate::playback_stream::runtime::Request::SetUnMute(index).into());
                    }
                }
                else{
                    reply_playback_doesnt_exist(request_id);
                }
            }
            Request::SetVolume(index,vol) => {
                const BASE: u32 =  0x10000;

                if let Some(pb) = self.playbacks.get(&index){
                    // pb.volume
                    let base = BASE as f32;
                    let len = pb.volume.len() as usize;
                    let mut pa_volume = libpulse_sys::volume::pa_cvolume{
                        channels: pb.volume.len(),
                        values: [0; libpulse_sys::sample::PA_CHANNELS_MAX as usize],
                    };
                    let mut is_diff = false; 
                    for i in 0..len{
                        pa_volume.values[i]=(base*vol) as u32;
                        if pa_volume.values[i] != pb.volume.get()[i].0{
                            is_diff = true;
                        } 
                    }
                    if is_diff{
                        transport_request(request_id,crate::playback_stream::runtime::Request::SetVolume(index,pa_volume.into()).into());
                    }else{
                        reply_ok(request_id);
                    }
                }else{
                    reply_playback_doesnt_exist(request_id);
                }
            }
            Request::MovePlayback(index_playback,index_device ) => {
                if let Some(pb) = self.playbacks.get(&index_playback){
                    if pb.sink == index_device{
                        reply_ok(request_id)
                    }else{
                        transport_request(request_id,crate::playback_stream::runtime::Request::MovePlayback(index_playback,index_device).into());
                    }
                }
                else{
                    reply_playback_doesnt_exist(request_id);
                }
            }
        }
    }

    fn handle_init_response(&mut self, responce: InitResponse){
        match responce {
            InitResponse::DefaultOutputName(default_ouput_name) =>  {
                self.output.set_default_output_device(default_ouput_name);
                self.output.sync_default_device();
            }
            InitResponse::ListOutputDevices(list) => {
                self.output.add_device_from_list(list);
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
            Event::VU(types,index_stream , peak_vol) => {
                self.send_message_to_gateway(crate::protocol::gw_bus::EventMessage::VU(types,index_stream,peak_vol));
            },
        }
    }

    fn handle_playback_stream_event(&mut self, event: playback_stream::Event){
        match event{
            playback_stream::Event::Added(pblist) => {
                for playback in pblist{
                    let app_name = if let Some (client) = self.clients.get(&playback.client){client.name.clone()} else{"".to_string()};
                    let playback_info = PlaybackStreamInfo::from(&playback, app_name);
                    self.send_message_to_gateway(crate::playback_stream::protocol::Event::Added(playback_info));
                    let index_playback = playback.index;
                    self.playbacks.insert(index_playback, playback);
                    if self.subscribe_stream{
                        self.send_message_to_audio_backend(MonitorRequest::SubscribePlayback(index_playback));
                    }
                }
            },
            playback_stream::Event::Remove(index) => {
                self.send_message_to_gateway(crate::playback_stream::protocol::Event::Removed(index));
                self.playbacks.remove(&index);
                //UnSubscribeStream
                if self.subscribe_stream{
                    self.send_message_to_audio_backend(MonitorRequest::UnSubscribeStream(index));
                }
            },
            playback_stream::Event::Update(pblist) => {
                for playback in pblist{
                    let index = playback.index;
                    if let Some(playback_state) = self.playbacks.get(&index){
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

    


    pub fn send_message_to_gateway<T>(&self, message: T) 
        where T: Into<gateway::MailBox>,{
        let _ = self.gateway.send(message.into());    
    }

    // pub fn send_message_to_worker <T> (&self, req: T)
    // where T: Into<worker::MailBox>,
    // {
    //     let _ =  self.worker.send(req.into());
    //     let _ = write(self.write_worker_pipe,&[1]);
    // }

    pub fn send_message_to_audio_backend<T> (&self, req: T)
    where T: Into<audio_backend::MailBox>,
    {
        let _ =  self.audio_backend.send(req.into());
        let _ = write(self.write_audio_backend_pipe,&[1]);
    }
}



