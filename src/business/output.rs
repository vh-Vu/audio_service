use std::collections::HashMap;
use libpulse_binding::volume::ChannelVolumes;

use crate::business::business::Business;
use crate::output::output::{Device,IndexDevice,NO_DEVICE};
use crate::output::protocol::DeviceInfo;
use crate::output;
use crate::protocol::bus_abe::{self, MonitorRequest};
use crate::protocol::gw_bus::*;
use crate::RequestId;


pub struct OutputBus{
    output_devices: HashMap<IndexDevice,Device>,
    default_output_device_index: IndexDevice,
    default_output_device: String,

}


impl OutputBus {
    pub fn set_default_output_device(&mut self, name: String){
        self.default_output_device = name;
    }

    pub fn add_device(&mut self, device: Device){
        self.output_devices.insert(device.index,device);
    }

    pub fn sync_default_device(&mut self){
        self.default_output_device_index = self.output_devices.values().find(|&device| device.name == self.default_output_device).unwrap().index;
    }

    pub fn get_default_device_index(&self) -> IndexDevice{
        self.default_output_device_index
    }

    pub fn is_device_mute(&self, index_device: IndexDevice) -> Option<bool>{
        self.output_devices.get(&index_device).map(|d| d.mute)
    }

    pub fn get_list_devices(&self) -> Vec<DeviceInfo> {
        self.output_devices.values().map(|d| DeviceInfo::from(d)).collect()
    }
    pub fn add_device_from_list(&mut self, list: Vec<Device>){
        list.into_iter().for_each(|d| self.add_device(d));
    }

    pub fn is_device_change(&self, device: &Device) -> Option<bool>{
        self.output_devices.get(&device.index).map(|d| d.mute != device.mute || d.volume != device.volume)
    }

    pub fn remove(&mut self, index_device: IndexDevice){
        self.output_devices.remove(&index_device);
    }

    pub fn is_default_device_change(&self, name: &[u8]) -> Option<bool>{
        if self.default_output_device.as_bytes() == name { Some(false) }
        else{
            self.output_devices.values().find(|&d| d.name.as_bytes() == name).map(|_| true)
        }
    }

    pub fn get_device_name_by_index(&self, index_device: IndexDevice) -> Option<String>{
        self.output_devices.get(&index_device).map(|d| d.name.clone())
    }

    pub fn is_existed_device(&self, index_device: IndexDevice) -> bool{
        self.output_devices.contains_key(&index_device)
    }

    pub fn get_output_device(&self, index_device: IndexDevice) -> Option<&Device>{
        self.output_devices.get(&index_device).map(|d| d)
    }

    pub fn get_list_outputs(&self) -> Vec<(u32,String)>{
        self.output_devices.values().map(|device| (device.index,device.name.clone())).collect()
    }
}

impl Default for OutputBus{
    fn default() -> Self {
        OutputBus { output_devices: HashMap::new(), default_output_device_index: NO_DEVICE, default_output_device: String::new()}
    }
}


impl Business {
    pub fn handle_output_events(&mut self, output_event: output::runtime::Event){
        type Event = output::runtime::Event;
        match output_event{
            Event::Removed(index_device) => {
                self.output.remove(index_device);
                self.send_message_to_gateway(output::protocol::Event::Removed(index_device));
                if self.subscribe_stream{
                    self.send_message_to_audio_backend(MonitorRequest::UnSubscribeStream(index_device));
                }
            },
            Event::DefaultChanged(name) => {
                match self.output.is_default_device_change(name.as_bytes()){
                    Some(is_change) => {
                        if is_change {
                            let old_default_index = self.output.get_default_device_index();
                            let old_name = self.output.default_output_device.clone();

                            self.output.set_default_output_device(name.clone());
                            self.output.sync_default_device();
                            let index_device = self.output.get_default_device_index();
                            self.send_message_to_gateway(output::protocol::Event::DefaultChanged(index_device));
                            
                            if self.subscribe_stream{
                                self.send_message_to_audio_backend(MonitorRequest::UnSubscribeStream(old_default_index));
                                self.send_message_to_audio_backend(MonitorRequest::UnSubscribeStream(index_device));
                                self.send_message_to_audio_backend(MonitorRequest::SubscribeOutput((index_device,name)));
                                self.send_message_to_audio_backend(MonitorRequest::SubscribeOutput((old_default_index,old_name)));
                            }
                        }
                    },
                    None => {
                        self.send_message_to_audio_backend( bus_abe::BusinessRequest::new(super::business::BUS_REQUEST,output::runtime::Request::SetDefault(name).into()));
                    } 
                }
            },
            Event::Added(device) |  Event::OutputChanged(device)=> {
                match self.output.is_device_change(&device){

                    Some(is_change) => {                        
                        if is_change{
                            let device_info =  output::protocol::DeviceInfo::from(&device);
                            self.output.add_device(device);
                            self.send_message_to_gateway(output::protocol::Event::Updated(device_info));
                        }
                    },
                    None => {
                        let index_device = device.index;
                        let name = device.name.clone();
                        let device_info =  output::protocol::DeviceInfo::from(&device);
                        self.output.add_device(device);
                        self.send_message_to_gateway(output::protocol::Event::Added(device_info));
                        if self.subscribe_stream{
                            self.send_message_to_audio_backend(MonitorRequest::SubscribeOutput((index_device,name)));
                        }
                    }
                }
            }
        }
    }



    pub fn handle_output_requests(&mut self,request_id: RequestId, request: output::protocol::Request){
        type Request = output::protocol::Request;
        type RuntimeRequest = output::runtime::Request;
        type BusinessRequest = bus_abe::BusinessRequest;
        let reply_ok = |request_id|  self.send_message_to_gateway(Reply{request_id,response: Response::OK});
        let reply_device_doesnt_exist = |request_id|  self.send_message_to_gateway(Reply{request_id,response: Response::Error("Device doesn’t exist".to_string())});
        let transport_request = |request_id, request| self.send_message_to_audio_backend( BusinessRequest::new(request_id,request));

        match request {
            Request::GetDefaultIndex => {
                let index_device = self.output.get_default_device_index();
                self.send_message_to_gateway(Reply{request_id,response: Response::GetDefaultIndex(index_device)})
            },
            Request::GetListDevices => {
                let list = self.output.get_list_devices(); 
                self.send_message_to_gateway(Reply{request_id,response: Response::GetOutputDevicesList(list)});

            },
            Request::SetDefault(index_device) => {
                if index_device == self.output.get_default_device_index(){
                    reply_ok(request_id);
                    return
                }
                match self.output.get_device_name_by_index(index_device) {
                    Some(name) => transport_request(request_id,RuntimeRequest::SetDefault(name).into()),
                    None => reply_device_doesnt_exist(request_id)
                }
            },
            Request::SetMute(index_device) =>{
                match self.output.is_device_mute(index_device){
                    Some(is_mute) => {
                        if is_mute {reply_ok(request_id)} else {transport_request(request_id,RuntimeRequest::SetMute(index_device).into())};
                    },
                    None =>  reply_device_doesnt_exist(request_id),
                };

            },
            Request::SetUnMute(index_device) => {
                match self.output.is_device_mute(index_device){
                    Some(is_mute) => {
                        if !is_mute {reply_ok(request_id)} else {transport_request(request_id,RuntimeRequest::SetUnmute(index_device).into())};
                    },
                    None =>  reply_device_doesnt_exist(request_id),
                };
            },

            Request::SetVolume(index_device,vol ) => {
                match self.output.get_output_device(index_device){
                    None => reply_device_doesnt_exist(request_id),
                    Some(device) => {
                        let actually_channels = device.volume.len() as usize;
                        let new_channels_volumne: ChannelVolumes = Business::create_volume_base_on_norm_base(vol, device.base.0, device.volume.len()).into();
                        let new = new_channels_volumne.get();
                        let old = device.volume.get();
                        let mut is_change = false;
                        for channel in 0..actually_channels{
                            if new[channel] != old[channel]{
                                is_change = true;
                                break;
                            }
                        }
                        if is_change{
                            transport_request(request_id,RuntimeRequest::SetVolume(index_device,new_channels_volumne).into())
                        }else{
                            reply_ok(request_id)
                        }
                    },
                }
            },
        };
    } 

}
