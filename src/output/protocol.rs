

#[derive(Debug)]

pub enum Request{
    SetVolume(u32,u8),
    SetMute(u32),
    SetUnMute(u32),
    SetDefault(u32),
    GetListDevices,
}

pub enum Event {
    
}

pub const GET_OUTPUTS: u8 = 0x01;
pub const SET_OUTPUT_MUTE: u8 = 0x02;
pub const SET_OUTPUT_UNMUTE: u8 = 0x03;
pub const SET_DEFAULT_OUTPUT: u8 = 0x04;
pub const SET_OUTPUT_VOLUME: u8 = 0x05;

pub const LIST_OUTPUTS: u8 = 0x10;
pub const OUTPUT_UPDATED: u8 = 0x11;
pub const OUTPUT_REMOVED: u8 = 0x12;
pub const OUTPUT_ADDED: u8 = 0x13;
pub const OUTPUT_DEFAULT_CHANGED: u8 = 0x14;


// pub 