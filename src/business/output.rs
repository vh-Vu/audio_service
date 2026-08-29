use std::collections::HashMap;
use crate::business::business::Business;
use crate::output::output::{Device,IndexDevice,NO_DEVICE};
use crate::output::protocol::DeviceInfo;
use crate::output;
use crate::playback_stream::playback_stream::IndexPlaybackStream;
use crate::protocol::bus_worker::{self, MonitorRequest};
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
    pub fn get_default_device_name(&self) -> &[u8]{
        self.default_output_device.as_bytes()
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
    pub fn create_volume_base_on_device_index(&self, index_device: IndexDevice, vol: f32) -> Option<Device>{
        if let Some(device) = self.output_devices.get(&index_device){
            let base = device.base.0 as f32;
            let len = device.volume.len() as usize;
            let mut pa_volume = libpulse_sys::volume::pa_cvolume{
                channels: device.volume.len(),
                values: [0; libpulse_sys::sample::PA_CHANNELS_MAX as usize],
            };
            for i in 0..len{
                pa_volume.values[i]=(base*vol) as u32;
            }
            Some(
                Device{index: index_device,name: device.name.clone(), alias: device.alias.clone(), mute: device.mute, volume: pa_volume.into(),base: device.base.clone()}
            )
        }else{
            None
        }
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
    pub fn handle_output_event(&mut self, output_event: output::runtime::Event){
        type Event = output::runtime::Event;
        match output_event{
            Event::REMOVED(index_device) => {
                // self.output_devices.remove(&index_device);
                self.output.remove(index_device);
                self.send_message_to_gateway(output::protocol::Event::REMOVED(index_device));
                if self.subscribe_stream{
                    self.send_message_to_audio_backend(MonitorRequest::UnSubscribeStream(index_device));
                }
            },
            Event::DEFAULT_CHANGED(name) => {
                match self.output.is_default_device_change(name.as_bytes()){
                    Some(is_change) => {
                        if is_change {
                            self.output.set_default_output_device(name);
                            self.output.sync_default_device();
                            let index_device = self.output.get_default_device_index();
                            self.send_message_to_gateway(output::protocol::Event::DEFAULT_CHANGED(index_device));
                        }
                    },
                    None => {
                        // self.send_message_to_worker( bus_worker::BusinessRequest::new(super::business::BUS_REQUEST,output::runtime::Request::SetDefault(name).into()));
                        self.send_message_to_audio_backend( bus_worker::BusinessRequest::new(super::business::BUS_REQUEST,output::runtime::Request::SetDefault(name).into()));
                    } 
                }
            },
            Event::ADDED(device) |  Event::OUTPUT_CHANGED(device)=> {
                match self.output.is_device_change(&device){
                    Some(is_change) => {
                        if is_change{
                            let device_info =  output::protocol::DeviceInfo::from(&device);
                            self.output.add_device(device);
                            self.send_message_to_gateway(output::protocol::Event::UPDATED(device_info));
                        }
                    },
                    None => {
                        let index_device = device.index;
                        let name = device.name.clone();
                        let device_info =  output::protocol::DeviceInfo::from(&device);
                        self.output.add_device(device);
                        self.send_message_to_gateway(output::protocol::Event::ADDED(device_info));
                        self.send_message_to_audio_backend(MonitorRequest::SubscribeOutput((index_device,name)));
                    }
                }
            }
        }
    }



    pub fn handle_output_request(&mut self,request_id: RequestId, request: output::protocol::Request){
        type Request = output::protocol::Request;
        type BusinessRequest = bus_worker::BusinessRequest;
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
                    Some(name) => transport_request(request_id,output::runtime::Request::SetDefault(name).into()),
                    None => reply_device_doesnt_exist(request_id)
                }
            },
            Request::SetMute(index_device) =>{
                match self.output.is_device_mute(index_device){
                    Some(is_mute) => {
                        if is_mute {reply_ok(request_id)} else {transport_request(request_id,output::runtime::Request::SetMute(index_device).into())};
                    },
                    None =>  reply_device_doesnt_exist(request_id),
                };
                self.send_message_to_audio_backend(MonitorRequest::UnSubscribeStreams);

            },
            Request::SetUnMute(index_device) => {
                match self.output.is_device_mute(index_device){
                    Some(is_mute) => {
                        if !is_mute {reply_ok(request_id)} else {transport_request(request_id,output::runtime::Request::SetUnmute(index_device).into())};
                    },
                    None =>  reply_device_doesnt_exist(request_id),
                };
                let playbacks = self.playbacks.keys().map(|&index| index).collect::<Vec<IndexPlaybackStream>>();
                self.send_message_to_audio_backend(MonitorRequest::SubscribePlaybacks(playbacks));
            },

            Request::SetVolume(index_device,vol ) =>{
                match self.output.create_volume_base_on_device_index(index_device,vol){
                    None => reply_device_doesnt_exist(request_id),
                    Some(device) => {
                        if let Some (is_change) = self.output.is_device_change(&device){
                            if is_change{
                                transport_request(request_id,output::runtime::Request::SetVolume(index_device,device.volume).into())
                            }else{
                                reply_ok(request_id)
                            }
                        }
                    }
                }
            },
        };
    } 

}
