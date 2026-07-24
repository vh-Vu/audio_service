use std::ffi::os_str::Display;
use std::rc::Rc;
use std::cell::{Ref,RefCell};
use std::sync::mpsc::{Receiver, Sender};
use std::os::fd::RawFd;
use std::os::fd::AsRawFd;
use libpulse_binding::volume::{ChannelVolumes, Volume, VolumeDB};
use nix::unistd::read; 
use libpulse_binding::mainloop::standard::{Mainloop as StandardMainloop, IterateResult};
use libpulse_binding::mainloop::api::Mainloop;
use libpulse_binding::context::{Context, State as ContextState,FlagSet};
use libpulse_binding::operation::Operation;
use libpulse_binding::context::introspect::{ServerInfo, SinkInfo};
use libpulse_binding::callbacks::ListResult;
use libpulse_binding::operation::State;
use colored::Colorize;
use crate::business::business;
use crate::RequestId;

pub enum MailBox{
    // Business(),/
    // Watcher(),//
    InitRequest(InitRequest),
    WatcherEvent,
    BusinessRequest,
}

pub enum InitRequest{
    GetOutputDevicesList,
    GetDefaultOutputDevice,
}

pub enum InitResponse{
    DefaultOutputName(String),
    ListOutputDevices(Vec<DeviceInfo>),
}
impl From<InitResponse> for business::MailBox{
    fn from(res: InitResponse) -> Self {
        business::MailBox::InitResponse(res)
    }
}
pub struct Worker{
    receiver: Receiver<MailBox>,
    read_pipe: RawFd,
    business: Sender<business::MailBox>,
}


impl Worker{
    pub fn new(receiver: Receiver<MailBox>, read_pipe: RawFd, business: Sender<business::MailBox>) -> Self{
        Self{
            receiver,
            read_pipe,
            business
        }
    }

    pub fn run(self){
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
        let keep_sinks_operation_callback_alive = Rc::new(RefCell::new(Vec::new()));
        let keep_server_operation_callback_alive = Rc::new(RefCell::new(Vec::new()));
        let real_worker = RealWorker::new(self.business, self.receiver, context.clone(),keep_sinks_operation_callback_alive.clone(),keep_server_operation_callback_alive.clone());
        // let real_worker = Rc::clone(&worker);
        let _io_event = mainloop.new_io_event(
            self.read_pipe.as_raw_fd(),
            libpulse_binding::mainloop::events::io::FlagSet::INPUT,
            Box::new(move |_io_ref,fd,_| {
                let mut buf = [0u8; 1];
                let _ = read(fd, &mut buf);
                println!("{} HREAD","[INFO]".cyan());

                real_worker.handle_pipe_event();
            })
        );

        loop{
            match  mainloop.iterate(true){
                IterateResult::Err(_) => {},
                IterateResult::Quit(_) =>{},
                IterateResult::Success(_) => {
                    keep_sinks_operation_callback_alive.borrow_mut().retain(|op| {
                        op.get_state() == State::Running
                    });
                    keep_server_operation_callback_alive.borrow_mut().retain(|op| {
                        op.get_state() == State::Running
                    });
                },   
            }
        }                
    }
}






struct RealWorker{
    business: Rc<RefCell<Sender<business::MailBox>>>,
    receiver: Receiver<MailBox>,
    context: Rc<RefCell<Context>>,
    keep_sinks_operation_callback_alive: Rc<RefCell<Vec<Operation<dyn FnMut(ListResult<&SinkInfo<'_>>) + 'static>>>>,
    keep_server_operation_callback_alive: Rc<RefCell<Vec<Operation<dyn FnMut(&ServerInfo<'_>) + 'static>>>>,
}

impl RealWorker{
    fn new(
        business: Sender<business::MailBox>,
        receiver: Receiver<MailBox>,
        context: Rc<RefCell<Context>>,
        keep_sinks_operation_callback_alive: Rc<RefCell<Vec<Operation<dyn FnMut(ListResult<&SinkInfo<'_>>) + 'static>>>>,
        keep_server_operation_callback_alive: Rc<RefCell<Vec<Operation<dyn FnMut(&ServerInfo<'_>) + 'static>>>>,
    ) -> Self{
        Self { 
            business: Rc::new(RefCell::new(business)), 
            receiver, context, keep_sinks_operation_callback_alive, keep_server_operation_callback_alive }
    }
    fn handle_pipe_event(&self){
        if let Ok(request) = self.receiver.recv(){
            match request {
                MailBox::InitRequest(init_request) => self.handle_init_request(init_request),
                _ => {},
            }
        }
    }

    fn handle_init_request(&self, init_request :InitRequest){
        let sender = self.business.clone();
        match init_request {
            InitRequest::GetDefaultOutputDevice => {
                self.get_default_output_device(move|name| {
                        RealWorker::send_message_to_business(&sender,InitResponse::DefaultOutputName(name));
                    }
                );
            },
            InitRequest::GetOutputDevicesList => self.get_list_output_device(move|list|{
                RealWorker::send_message_to_business(&sender, InitResponse::ListOutputDevices(list));
            }),
        }
    }




    fn get_default_output_device<F>(&self, callback: F)
    where F: Fn(String) + 'static,
    {
        let op: Operation<dyn FnMut(&ServerInfo<'_>) + 'static> = self.context.borrow_mut().introspect().get_server_info(move |res| {
            
            let default_device_name: String = res.default_sink_name.as_ref().map(|cow| cow.to_string()).unwrap();
            callback(default_device_name);
        });
        self.keep_server_operation_callback_alive.borrow_mut().push(op);
    }


    fn get_list_output_device<F>(&self, callback: F)
    where F: Fn(Vec<DeviceInfo>) + 'static,
    {
        let mut list_device: Vec<DeviceInfo> = Vec::new();
        let op = self.context.borrow_mut().introspect().get_sink_info_list(move |sinks|{
            match sinks{
                ListResult::Item(item) => {
                        // let t: DeviceInfo = item.into();
                        list_device.push(item.into());
                }
                ListResult::End => {
                    let final_list = std::mem::take(&mut list_device);
                    callback(final_list);
                }
                _ => {},
            }
        });
        self.keep_sinks_operation_callback_alive.borrow_mut().push(op);
    }
    


    fn send_message_to_business<T>(sender: &Rc<RefCell<Sender<business::MailBox>>>, message: T)
    where T: Into<business::MailBox>
    {
        sender.borrow().send(message.into()).ok();
    }
}


pub type IndexDevice = u32;
pub struct DeviceInfo{
    pub name: String,
    pub index: IndexDevice,
    pub alias: String,
    pub mute: bool,
    pub volume: ChannelVolumes,
    pub base: Volume,
}

use libpulse_binding::context::introspect;
impl<'a> From<&'a introspect::SinkInfo<'a>> for DeviceInfo {
    fn from(sink_info: &'a introspect::SinkInfo<'a>) -> Self {
        DeviceInfo { 
            name: sink_info.name.as_ref().map(|cow| cow.to_string()).unwrap_or("".to_string()),
            index: sink_info.index,
            alias: sink_info.description.as_ref().map(|cow| cow.to_string()).unwrap_or("".to_string()),
            mute: sink_info.mute,
            volume: sink_info.volume,
            base: sink_info.base_volume,
        }
    }
}

use std::fmt;
impl fmt::Display for DeviceInfo {
     fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Device {}\nName {}\nVolume:\n",self.index,self.alias)
    }
}