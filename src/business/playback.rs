use std::collections::HashMap;
use libpulse_binding::volume::ChannelVolumes;

use crate::RequestId;
use crate::business::business::Business;
use crate::client::client::{self, IndexClient,Client};
use crate::output::output::IndexDevice;
use crate::playback_stream::playback_stream::{self,IndexPlaybackStream,PlaybackStream};
use crate::playback_stream::protocol::PlaybackStreamInfo;
use crate::protocol::bus_abe::MonitorRequest;
use crate::protocol::gw_bus::*;


pub struct PlaybackBus{
    clients: HashMap<IndexClient,Client>,
    pub playbacks: HashMap<IndexPlaybackStream,PlaybackStream>,
}


impl PlaybackBus{
    pub fn new() -> Self {
        Self { clients: HashMap::new(), playbacks: HashMap::new() }
    }

    pub fn get_playbacks_stream_info(&self) ->  Vec<PlaybackStreamInfo>{
        self.playbacks.values().map(|playback_stream|{
            PlaybackStreamInfo::from(playback_stream,self.get_client_name(playback_stream.client))
        }).collect()
    }
    pub fn get_playback(&self, index: IndexPlaybackStream) -> Option<&PlaybackStream>{
        self.playbacks.get(&index)
    }
    pub fn is_playback_mute(&self, index: IndexPlaybackStream) -> Option<bool>{
        self.playbacks.get(&index).map(|playback| playback.mute)
    }
    pub fn get_output_index_of_playback(&self, index: IndexPlaybackStream) -> Option<IndexDevice>{
        self.playbacks.get(&index).map(|playback| playback.sink)
    }

    pub fn add_playback(&mut self, playback: PlaybackStream){
        self.playbacks.insert(playback.index,playback);
    }

    fn add_client(&mut self,client: Client){
        self.clients.insert(client.index,client);
    }
    pub fn get_list_index_of_playback(&self) -> Vec<IndexPlaybackStream> {
        self.playbacks.keys().map(|&index| index).collect()
    }
    pub fn add_clients(&mut self, clients: Vec<Client>){
        for client in clients{
            self.add_client(client);
        }
    }

    pub fn add_playbacks(&mut self, playbacks: Vec<PlaybackStream>){
        for playback in playbacks{
            self.add_playback(playback);
        }
    }

    pub fn remove_playback(&mut self, index: IndexPlaybackStream){
        self.playbacks.remove(&index);
    }
    pub fn remove_client(&mut self, index: IndexClient){
        self.clients.remove(&index);
    }
    pub fn get_client_name(&self,index: IndexClient) -> String{
        if let Some (client) = self.clients.get(&index){client.name.clone()} else{"".to_string()}
    }

}


impl Business {
    pub fn handle_playback_events(&mut self, event: playback_stream::Event){
        type Event = playback_stream::Event;
        type ProtocolEvent = crate::playback_stream::protocol::Event;
        match event{
            Event::Added(playbacks) | Event::Update(playbacks) => {

                for playback in playbacks{
                    let index = playback.index;

                    // update playback
                    if let Some(_) =  self.playback.get_playback(index){
                        let app_name = self.playback.get_client_name(playback.client);
                        let playback_info = PlaybackStreamInfo::from(&playback, app_name);
                        self.send_message_to_gateway(ProtocolEvent::Updated(playback_info));
                        self.playback.add_playback(playback);
                    }
                    // Add playback
                    else{
                        let index_playback = playback.index;
                        let app_name = self.playback.get_client_name(playback.client);
                        let playback_info = PlaybackStreamInfo::from(&playback, app_name);
                        self.playback.add_playback(playback);

                        self.send_message_to_gateway(ProtocolEvent::Added(playback_info));
                        if self.subscribe_stream{
                            self.send_message_to_audio_backend(MonitorRequest::SubscribePlayback(index_playback));
                        }
                    }                   
                }
            },
            Event::Remove(index) => {
                self.playback.remove_playback(index);
                self.send_message_to_gateway(ProtocolEvent::Removed(index));
                if self.subscribe_stream{
                    self.send_message_to_audio_backend(MonitorRequest::UnSubscribeStream(index));
                }
            },
            
        }
    }

    pub fn handle_client_events(&mut self, event: client::Event){
        match event {
            client::Event::Added(clients) => self.playback.add_clients(clients),
            client::Event::Remove(index) => self.playback.remove_client(index),
        }
    }
    pub fn handle_playback_requests(&mut self, request_id: RequestId, request: crate::playback_stream::protocol::Request) {
        type Request = crate::playback_stream::protocol::Request;
        type RuntimeRequest = crate::playback_stream::runtime::Request;
        type BusinessRequest = crate::protocol::bus_abe::BusinessRequest;
        let reply_ok = |request_id|  self.send_message_to_gateway(Reply{request_id,response: Response::OK});
        let reply_playback_doesnt_exist = |request_id|  self.send_message_to_gateway(Reply{request_id,response: Response::Error("Playback doesn’t exist".to_string())});
        let transport_request = |request_id, request| self.send_message_to_audio_backend( BusinessRequest::new(request_id,request));

        match request {
            Request::GetPlaybacks => {
                let list = self.playback.get_playbacks_stream_info();
                self.send_message_to_gateway(Reply{request_id,response: Response::GetPlaybackList(list)});
            },
            Request::SetMute(index) => {
                match self.playback.is_playback_mute(index){
                    Some(mute) => {
                        if mute{ reply_ok(request_id)}
                        else { transport_request(request_id,RuntimeRequest::SetMute(index).into())}
                    },
                    None => { reply_playback_doesnt_exist(request_id)}
                }
            },
            Request::SetUnMute(index) => {
                match self.playback.is_playback_mute(index){
                    Some(mute) => {
                        if !mute{ reply_ok(request_id)}
                        else { transport_request(request_id,RuntimeRequest::SetUnMute(index).into())}
                    },
                    None => { reply_playback_doesnt_exist(request_id)}
                }
            }
            Request::SetVolume(index,vol) => {
                const BASE: u32 =  0x10000;

                if let Some(pb) =  self.playback.get_playback(index){
                    let actually_channels = pb.volume.len() as usize;
                    let cv: ChannelVolumes = Business::create_volume_base_on_norm_base(vol, BASE, actually_channels as u8).into();
                    let old =  pb.volume.get();
                    let new = cv.get();
                    let mut is_diff = false; 
                    for channel in 0..actually_channels{
                        if new[channel] != old[channel]{
                            is_diff = true;
                            break;
                        }
                    }
                    if is_diff{
                        transport_request(request_id,crate::playback_stream::runtime::Request::SetVolume(index,cv).into());
                    }else{
                        reply_ok(request_id);
                    }
                }else{
                    reply_playback_doesnt_exist(request_id);
                }
            }
            Request::MovePlayback(index_playback,index_device ) => {
                if let Some(device_index) = self.playback.get_output_index_of_playback(index_playback){
                    if self.output.is_existed_device(index_device) {
                        if device_index == index_device{
                            reply_ok(request_id)
                        }else{
                            transport_request(request_id,RuntimeRequest::MovePlayback(index_playback,index_device).into());
                        }
                    }else{
                        self.send_message_to_gateway(Reply{request_id,response: Response::Error("Device doesn’t exist".to_string())});
                    }
                }
                else{
                    reply_playback_doesnt_exist(request_id);
                }
            }
        }

    }  
}