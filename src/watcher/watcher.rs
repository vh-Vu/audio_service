use std::sync::mpsc::Sender;
use std::os::fd::RawFd;    
use libpulse_binding::context::subscribe::Facility::Client;
use pulsectl::Handler;
use libpulse_binding::context::subscribe::{Facility, Operation,InterestMaskSet};
use nix::unistd::write; 

use crate::{business::business};
use crate::worker::worker;
use crate::{client, output, playback_stream};
use crate::protocol::watcher_worker::*;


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
        let handler = Handler::connect("audio_service_watcher").unwrap();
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
                                    let _ = bus_sender.send(output::runtime::Event::REMOVED(index).into());
                                },
                                Operation::New => Watcher::send_message_to_worker(wk_sender,write_worker_pipe,OutputEvent::Added(index)),
                                Operation::Changed => Watcher::send_message_to_worker(wk_sender, write_worker_pipe, OutputEvent::Changed(index)),
                            }
                        } 
                       
                    },
                    Some(Facility::Server) => Watcher::send_message_to_worker(wk_sender,write_worker_pipe,OutputEvent::DefaultChanged),
                    Some(Facility::Client) => {
                        if let Some(op) = operation{
                            match op {
                                Operation::New =>     Watcher::send_message_to_worker(wk_sender, write_worker_pipe, Event::ClientAdded(index)),
                                Operation::Removed =>   { let _ = bus_sender.send(client::client::Event::Remove(index).into());}
,
                                 _ => {},
                            }
                        }
                    }
                    Some(Facility::SinkInput) => {
                        if let Some(op) = operation{
                            match op {
                                Operation::New => Watcher::send_message_to_worker(wk_sender, write_worker_pipe, Event::PlaybackAdded(index)),
                                Operation::Removed =>    { let _ = bus_sender.send(playback_stream::playback_stream::Event::Remove(index).into());}
                                _ => {Watcher::send_message_to_worker(wk_sender, write_worker_pipe, Event::PlaybackChanged(index))},

                            }
                        }
                    }
                    _ => {}
                } 
            }

        )));
        let mask = InterestMaskSet::SINK| InterestMaskSet::SERVER | InterestMaskSet::CLIENT | InterestMaskSet::SINK_INPUT ;
        handler.context.borrow_mut().subscribe(mask, |_| {});
        loop {
            handler.mainloop.borrow_mut().iterate(true);
        }
    }

    fn send_message_to_worker<T>(sender: Sender<worker::MailBox>, write_worker_pipe:RawFd, message: T)
    where T: Into<worker::MailBox>
    {
        let _ = sender.send(message.into());
        let _ = write(write_worker_pipe,&[1]);
    }
    
}

