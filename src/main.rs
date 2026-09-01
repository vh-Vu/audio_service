mod gateway;
mod business;
mod output;
mod protocol;
mod playback_stream;
mod client;
mod audio_backend;
use std::thread;
use std::sync::mpsc::channel;
use crate::audio_backend::audio_backend::audio_backend::AudioBackend;
use crate::gateway::gateway::*;
use crate::business::business::*;
use nix::unistd::{pipe}; 

pub type RequestId = u64;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (tx_gw,rx_gw) = channel::<gateway::gateway::MailBox>();
    let (tx_bus,rx_bus) = channel::<business::business::MailBox>();
    let tx_bus_clone = tx_bus.clone();
    let tx_gw_clone = tx_gw.clone();
    thread::spawn(move|| {
        let mut gateway = Gateway::new(tx_gw_clone,rx_gw,tx_bus_clone);
        let _ = gateway.run();
    });
    let ( read_pipe,write_pipe) = pipe().unwrap();
    
    let tx_bus_clone = tx_bus.clone();

    let (tx_be,rx_be) = channel::<audio_backend::audio_backend::MailBox>();
    let tx_audio_be = tx_be.clone();
    thread::spawn(move || {
        AudioBackend::run(tx_bus_clone, tx_be, rx_be,write_pipe, read_pipe);
    });
    let mut business = Business::new(rx_bus, tx_gw, tx_audio_be, write_pipe);
    business.run();
    Ok(())
}
