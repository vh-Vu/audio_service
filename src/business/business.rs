
use std::sync::mpsc::{Receiver, Sender};
use std::os::fd::RawFd;    
use crate::business::output::OutputBus;
use crate::business::playback::PlaybackBus;
use crate::gateway::gateway::{self};
use crate::playback_stream::playback_stream;
use crate::{RequestId, audio_backend::audio_backend};
use nix::unistd::{write};
use crate::output;
use crate::protocol::bus_abe::{self,InitRequest,InitResponse, MonitorRequest};
use crate::protocol::gw_bus::*;
use crate::client::client;
pub enum MailBox{
    Request(GatewayRequest),
    Reply(bus_abe::Reply),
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
    audio_backend_mailbox: Sender<audio_backend::MailBox>,
    write_audio_backend_pipe: RawFd,
    receiver: Receiver<MailBox>,
    gateway_mailbox: Sender<gateway::MailBox>,
    pub playback: PlaybackBus,
    pub output: OutputBus,
    pub subscribe_stream: bool,
}

pub const BUS_REQUEST: RequestId = u64::MAX;

impl Business{
    pub fn new(
        receiver: Receiver<MailBox>,
        gateway_mailbox: Sender<gateway::MailBox>,
        audio_backend_mailbox: Sender<audio_backend::MailBox>,
        write_audio_backend_pipe: RawFd,
    ) -> Self{
        Self{
            receiver,
            gateway_mailbox,
            output: OutputBus::default(),
            audio_backend_mailbox,
            write_audio_backend_pipe,
            subscribe_stream: false,
            playback: PlaybackBus::new()
        }
    }


    pub fn run(&mut self){
        // Init
        self.send_message_to_audio_backend(InitRequest::GetOutputDevicesList);
        self.send_message_to_audio_backend(InitRequest::GetDefaultOutputDevice);
        self.send_message_to_audio_backend(InitRequest::GetPlaybackStreamList);
        self.send_message_to_audio_backend(InitRequest::GetClientsUsingOutputList);

        while let Ok(message) = self.receiver.recv(){
            match message {
                MailBox::Request(gateway_request) => self.handle_gateway_message(gateway_request),
                MailBox::InitResponse(response ) => self.handle_init_responses(response),
                MailBox::Event(event) => self.handle_events(event),
                MailBox::Reply(reply) => self.handle_reply(reply),
            }
        }
    }

    fn handle_reply(&self, output_reply: bus_abe::Reply){
        let accept = output_reply.appcept;
        if output_reply.request_id != BUS_REQUEST{
            self.send_message_to_gateway(Reply{request_id: output_reply.request_id, response: if accept {Response::OK} else {Response::Error("Cannot exc".to_string())}});
        }
    }
    fn handle_gateway_message(&mut self, gateway_request: GatewayRequest){
        let (request_id,gw_request) = (gateway_request.request_id,gateway_request.request);
        match gw_request {
            Request::Output(request) => self.handle_output_requests(request_id,request),
            Request::Playback(request) => self.handle_playback_requests(request_id,request),
            Request::RecordStream(req) =>  self.handle_record_stream_request(req),
        }
    }
    
    fn handle_record_stream_request(&mut self, req: bool){
        self.subscribe_stream = req;
        if self.subscribe_stream{
            let list_outputs = self.output.get_list_outputs();
            self.send_message_to_audio_backend(MonitorRequest::SubscribeOutputs(list_outputs));
            let list_playbacks = self.playback.get_list_index_of_playback();

            self.send_message_to_audio_backend(MonitorRequest::SubscribePlaybacks(list_playbacks));
        }
        else{
            self.send_message_to_audio_backend(MonitorRequest::UnSubscribeStreams);
        }
    }
    
    fn handle_init_responses(&mut self, responce: InitResponse){
        match responce {
            InitResponse::DefaultOutputName(default_ouput_name) =>  {
                self.output.set_default_output_device(default_ouput_name);
                self.output.sync_default_device();
            }
            InitResponse::ListOutputDevices(list) => {
                self.output.add_device_from_list(list);
            },
            InitResponse::ListClientUsingOutput(list) => {
                self.playback.add_clients(list);
            }
            InitResponse::ListPlaybackStream(list) => {
                self.playback.add_playbacks(list);

            }
        }
    }


    fn handle_events(&mut self, event: Event){
        match event{
            Event::Output(output_event) => self.handle_output_events(output_event),
            Event::Client(client_event) => self.handle_client_events(client_event),
            Event::PlaybackStream(playback_stream_event) =>  self.handle_playback_events(playback_stream_event),
            Event::VU(types,index_stream , peak_vol) => {
                self.send_message_to_gateway(crate::protocol::gw_bus::EventMessage::VU(types,index_stream,peak_vol));
            },
        }
    }



    pub fn create_volume_base_on_norm_base(vol: f32, base: u32,channels: u8) -> libpulse_sys::pa_cvolume {
        let base = base as f32;
        let mut pa_volume = libpulse_sys::volume::pa_cvolume{
            channels,
            values: [0; libpulse_sys::sample::PA_CHANNELS_MAX as usize],
        };
        for channel in 0..(channels as usize){
            pa_volume.values[channel]=(base*vol) as u32;
        }
        pa_volume
    } 

    pub fn send_message_to_gateway<T>(&self, message: T) 
        where T: Into<gateway::MailBox>,{
        let _ = self.gateway_mailbox.send(message.into());    
    }

    pub fn send_message_to_audio_backend<T> (&self, req: T)
    where T: Into<audio_backend::MailBox>,
    {
        let _ =  self.audio_backend_mailbox.send(req.into());
        let _ = write(self.write_audio_backend_pipe,&[1]);
    }
}



