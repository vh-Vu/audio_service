use std::sync::mpsc::Sender;
use std::os::fd::RawFd;    
use pulsectl::Handler;
use libpulse_binding::context::subscribe::{Facility, Operation,InterestMaskSet};
use nix::unistd::write; 

use crate::business::business::MailBox::Event;
use crate::watcher::event::OutputEvent;
use crate::{business::business};
use crate::worker::worker;
use crate::output::runtime;

pub enum WatcherEvent{
    Output(OutputEvent),
}



pub struct Watcher{
    business: Sender<business::MailBox>, 
    worker: Sender<worker::MailBox>,
    write_worker_pipe: RawFd,
}

impl Watcher {
    pub fn new(
        business: Sender<business::MailBox>, 
        worker: Sender<worker::MailBox>,
        write_worker_pipe: RawFd) -> Self{
        
        Self { business, worker, write_worker_pipe }
    }

    pub fn run(&self) {
        let mut handler = Handler::connect("audio_service_watcher").unwrap();
        let wk_sender = self.worker.clone();
        let bus_sender = self.business.clone();
        let write_worker_pipe = self.write_worker_pipe.clone();
        handler.context.borrow_mut().set_subscribe_callback(Some(Box::new(
            move | facility: Option<Facility>, operation: Option<Operation>, index: u32| -> () {
                let wk_sender = wk_sender.clone();
                let write_worker_pipe = write_worker_pipe.clone();
                match facility{
                    Some(Facility::Sink) => {
                        if let Some(op) = operation{
                            match op {
                                Operation::Removed => {
                                    bus_sender.send(runtime::Event::REMOVED(index).into()).ok();
                                },
                                Operation::New => Watcher::send_message_to_worker(wk_sender,write_worker_pipe,OutputEvent::Added(index)),
                                Operation::Changed => Watcher::send_message_to_worker(wk_sender, write_worker_pipe, OutputEvent::Changed(index)),
                            }
                        } 
                       
                    },
                    Some(Facility::Server) => Watcher::send_message_to_worker(wk_sender,write_worker_pipe,OutputEvent::DefaultChanged),
                    _ => {}
                } 
            }

        )));
        let mask = InterestMaskSet::SINK| InterestMaskSet::SERVER;
        handler.context.borrow_mut().subscribe(mask, |_| {});
        loop {
            handler.mainloop.borrow_mut().iterate(true);
        }
    }

    // sua sau
    fn send_message_to_worker(sender: Sender<worker::MailBox>,write_worker_pipe:RawFd, message: OutputEvent){
        sender.send(message.into()).ok();
        write(write_worker_pipe,&[1]).ok();
    }
    
}

