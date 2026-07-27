use libpulse_binding::volume::{ChannelVolumes, Volume};

use crate::business::business;

use super::output::{IndexDevice,DeviceInfo,Changed};

pub enum Event{
    REMOVED(IndexDevice),
    VOLUME_CHANGED(Changed),
    DEFAULT_CHANGED(String),
    ADDED(DeviceInfo)
}

