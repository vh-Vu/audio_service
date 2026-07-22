// use crate::{gateway::message::Request};

use std::thread;
use std::sync::mpsc::channel;

use crate::gateway::gateway::*;
use crate::business::business::*;
mod gateway;
mod business;
mod worker;
// use crate::gateway::gateway;

// mod protocol;
// mod audio;
// use colored::Colorize;
// // use adudio::mod;
// use protocol::{GatewayMailBox,GatewayResponse};
// use std::sync::mpsc::channel;
// use crate::{audio::AudioSystem, protocol::{GlobalMessage, OutputEvent, RuntimeEvent}};
// use gatew1ay::GatewayManagement;
// // mod audio;

pub type RequestId = u64;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (tx_gw,rx_gw) = channel::<gateway::gateway::MailBox>();
    let (tx_bus,rx_bus) = channel::<business::business::MailBox>();
    let tx_gw_clone = tx_gw.clone();
    thread::spawn(move|| {
        let mut gateway = Gateway::new(tx_gw_clone,rx_gw,tx_bus.clone());
        gateway.run();
    });

    let mut business = Business::new(rx_bus, tx_gw);
    business.run();
    Ok(())
}
