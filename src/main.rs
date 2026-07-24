// use crate::{gateway::message::Request};
mod gateway;
mod business;
mod worker;

use std::thread;
use std::sync::mpsc::channel;
use std::os::fd::RawFd;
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
        gateway.run();
    });
    let ( read_pipe,write_pipe) = pipe().unwrap();
    let (tx_worker,rx_worker) = channel::<worker::worker::MailBox>();
    
    let tx_bus_clone = tx_bus.clone();
    thread::spawn(move|| {
        let mut worker = Worker::new(rx_worker, read_pipe, tx_bus_clone);
        worker.run();
    });
    let mut business = Business::new(tx_worker,rx_bus, tx_gw,write_pipe);
    business.run();
    Ok(())
}
