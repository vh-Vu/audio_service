pub const GET_OUTPUTS: u8 = 0x01;
pub const GET_DEFAULT_OUTPUT: u8 = 0x02;
pub const SET_OUTPUT_MUTE: u8 = 0x03;
pub const SET_OUTPUT_UNMUTE: u8 = 0x04;
pub const SET_DEFAULT_OUTPUT: u8 = 0x05;
pub const SET_OUTPUT_VOLUME: u8 = 0x06;

pub const LIST_OUTPUTS: u8 = 0x11;
pub const DEFAULT_OUTPUT: u8 = 0x12;

pub const OUTPUT_UPDATED: u8 = 0x13;
pub const OUTPUT_REMOVED: u8 = 0x14;
pub const OUTPUT_ADDED: u8 = 0x15;
pub const OUTPUT_DEFAULT_CHANGED: u8 = 0x16;

pub const OK: u8 = 0xF0;
pub const ERROR: u8 = 0xFF; 

pub const GET_PLAYBACKS: u8 = 0x21;
pub const SET_PLAYBACK_MUTE: u8 = 0x22;
pub const SET_PLAYBACK_UNMUTE: u8 = 0x23;
pub const SET_PLAYBACK_VOLUME: u8 = 0x24;
pub const MOVE_PLAYBACK: u8 = 0x25;

pub const LIST_PLAYBACKS: u8 = 0x31;
pub const PLAYBACK_UPDATED: u8 = 0x32;
pub const PLAYBACK_REMOVED: u8 = 0x33;
pub const PLAYBACK_ADDED: u8 = 0x34;



pub const SUBSCRIBE_VU: u8 = 0x81;
pub const UNSUBSCRIBE_VU: u8 = 0x82;
pub const STREAM_VU_UPDATED: u8 = 0x83; 
