// use crate::business::business::Business;
use std::collections::HashMap;
use crate::output::output::{Device,IndexDevice,NO_DEVICE};
use crate::output::protocol::DeviceInfo;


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
}

impl Default for OutputBus{
    fn default() -> Self {
        OutputBus { output_devices: HashMap::new(), default_output_device_index: NO_DEVICE, default_output_device: String::new()}
    }
}