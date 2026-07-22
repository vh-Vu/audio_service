use std::rc::Rc;
use std::cell::{Ref,RefCell};
use std::sync::mpsc::{Receiver, Sender};    
use libpulse_binding::mainloop::standard::{Mainloop as StandardMainloop, IterateResult};
use libpulse_binding::mainloop::api::Mainloop;
use libpulse_binding::context::{Context, State as ContextState,FlagSet};
use libpulse_binding::operation::Operation;
use libpulse_binding::context::introspect::{ServerInfo, SinkInfo};
use libpulse_binding::callbacks::ListResult;
use libpulse_binding::operation::State;

use crate::RequestId;

pub enum MailBox{
    Business(),
    Watcher(),
}
pub struct Worker{
    receiver: Receiver<MailBox>,
    // business: Sender<
}


impl Worker{
    pub fn new(receiver: Receiver<MailBox>) -> Self{
        Self{
            receiver,
        }
    }

    pub fn run(){
        let mut mainloop = StandardMainloop::new().unwrap();
        let mut context = Context::new(&mainloop, "audio_service_worker").unwrap();

        context.connect(None, FlagSet::NOFLAGS, None).unwrap();


                loop {
            mainloop.iterate(true);
            match context.get_state() {
                ContextState::Ready => break,
                ContextState::Failed | ContextState::Terminated => panic!("{} Fail to connect PA server","[WORKER]".red()),
                _ => {}
            }
        }

        let context = Rc::new(RefCell::new(context));
        let active_operations_sinks = Rc::new(RefCell::new(Vec::new()));
        let active_operations_sever = Rc::new(RefCell::new(Vec::new()));                
    }
}