#[derive(Debug)]

pub enum Request{
    SetVolume(u32,u8),
    Mute(u32),
    UnMute(u32),
    SetDefault(u32),
    GetListDevices,
}


pub (in crate::gateway) const GET_LIST_DEVICES: u8 = 1;
pub (in crate::gateway) const SET_MUTE: u8 = 2;
pub (in crate::gateway) const SET_UNMUTE: u8 = 3;
pub (in crate::gateway) const SET_DEFAULT: u8 = 4;
pub (in crate::gateway) const CHANGE_VOLUME: u8 = 5;
