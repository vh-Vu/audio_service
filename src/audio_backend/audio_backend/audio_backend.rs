use libpulse_binding::mainloop::standard::{Mainloop as StandardMainloop, IterateResult};
use libpulse_binding::context::{Context, State as ContextState,FlagSet};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender};
use crate::audio_backend::record_stream_peak::StreamPeak;
use crate::business::business::{self};
use super::super::watcher;
use super::super::worker::Worker;
use std::os::fd::RawFd;
use libpulse_binding::mainloop::api::Mainloop;
use std::os::fd::AsRawFd;
use nix::unistd::read; 
use super::{MailBox};



pub struct AudioBackend{
    mainloop: StandardMainloop,
    pub context: Rc<RefCell<Context>>,
    pub business: Sender<business::MailBox>,
    receiver: Receiver<MailBox>,
    pub worker: Worker,
    pub stream_record: StreamPeak,
}


impl AudioBackend{
    pub fn run( business: Sender<business::MailBox>, sender: Sender<MailBox>,receiver: Receiver<MailBox>, write_pipe: RawFd, read_pipe: RawFd){
        let mut mainloop = StandardMainloop::new().unwrap();
        let mut context = Context::new(&mainloop, "audio_service_worker").unwrap();
        context.connect(None, FlagSet::NOFLAGS, None).unwrap();
        loop {
            mainloop.iterate(true);
            match context.get_state() {
                ContextState::Ready => break,
                ContextState::Failed | ContextState::Terminated => panic!("{} Fail to connect PA server","[WORKER]"),
                _ => {}
            }
        }
        watcher::register(&mut context, business.clone(),sender,write_pipe);
        let context = Rc::new(RefCell::new(context));
        let mut backend = Self { mainloop, context, business, receiver, worker: Worker::new(), stream_record: StreamPeak::new()};
        backend.start(read_pipe);
    }

    fn start(&mut self, read_pipe: RawFd){
        let _io_event = self.mainloop.new_io_event(
            read_pipe.as_raw_fd(),
            libpulse_binding::mainloop::events::io::FlagSet::INPUT,
            Box::new(move |_io_ref,fd,_| {
                let mut buf = [0u8; 1];
                let _ = read(fd, &mut buf);
            })
        );

        loop{
            match self.mainloop.iterate(true){
                IterateResult::Err(_) => {},
                IterateResult::Quit(_) =>{},
                IterateResult::Success(_) => {
                    self.process();
                    self.worker.retain_callback();
                },   
            }
        }
    }

    fn process(&mut self){
        while let Ok(rev) = self.receiver.try_recv() {   
            match rev {
                MailBox::InitRequest(req) => self.handle_init_request(req),
                MailBox::Event(event) => self.handle_event(event),
                MailBox::Business(req) => self.handle_request(req),
                MailBox::Monitor(req) => self.handle_monitor_request(req),
            }
        }
    }
}