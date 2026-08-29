// use crate::{gateway::message::Request};
mod gateway;
mod business;
mod worker;
mod watcher;
mod output;
mod protocol;
mod playback_stream;
mod client;
mod audio_backend;
use std::thread;
use std::sync::mpsc::channel;
use crate::audio_backend::audio_backend::audio_backend::AudioBackend;
use crate::watcher::watcher::Watcher;
use crate::{gateway::gateway::*, worker::worker::Worker};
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
    let (tx_worker,rx_worker) = channel::<worker::worker::MailBox>();
    
    let tx_bus_clone = tx_bus.clone();
    // thread::spawn(move|| {
    //     let worker = Worker::new(rx_worker, read_pipe, tx_bus_clone);
    //     worker.run();
    // });
    // let tx_worker_clone = tx_worker.clone();
    // let tx_bus_clone = tx_bus.clone();

    // thread::spawn(move|| {
    //     let watcher = Watcher::new(tx_bus, tx_worker_clone, write_pipe);
    //     watcher.run();
    // });

    let (tx_be,rx_be) = channel::<audio_backend::audio_backend::MailBox>();
    let tx_audio_be = tx_be.clone();
    thread::spawn(move || {
        AudioBackend::run(tx_bus_clone, tx_be, rx_be,write_pipe, read_pipe);
    });
    let mut business = Business::new(rx_bus, tx_gw, tx_audio_be, write_pipe);
    business.run();
    Ok(())
}
