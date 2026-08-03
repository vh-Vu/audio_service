use std::ffi::os_str::Display;
use std::process::Output;
use std::rc::Rc;
use std::cell::{Ref,RefCell};
use std::sync::mpsc::{Receiver, Sender};
use std::os::fd::RawFd;
use std::os::fd::AsRawFd;
use libpulse_binding::mainloop::signal::Event;
use nix::unistd::read; 
use libpulse_binding::mainloop::standard::{Mainloop as StandardMainloop, IterateResult};
use libpulse_binding::mainloop::api::Mainloop;
use libpulse_binding::context::{Context, State as ContextState,FlagSet};
use libpulse_binding::operation::Operation;
use libpulse_binding::context::introspect::{ServerInfo, SinkInfo};
use libpulse_binding::callbacks::ListResult;
use libpulse_binding::operation::State;
use colored::Colorize;
use crate::business::business::{self, InitRequest};
use crate::{RequestId, output};
use crate::watcher::event::{self, OutputEvent};
use crate::watcher::watcher::WatcherEvent;
use crate::output::output::{DeviceInfo, IndexDevice};
use std::any::Any;
pub enum MailBox{
    // Business(),/
    // Watcher(),//
    InitRequest(InitRequest),
    WatcherEvent(WatcherEvent),
    Business(BusinessRequest),
}

pub struct BusinessRequest{
    pub request_id: RequestId,
    pub request: Request,
}


impl From<BusinessRequest> for MailBox{
    fn from(req: BusinessRequest) -> Self {
        MailBox::Business(req)
    }
}

pub enum Request {
    Output(output::runtime::Request)
}


// impl From<Request> for MailBox {
//     fn from(request: Request) -> Self {
//         MailBox::Business(
//             Request::Output()
//         )
//     }
// }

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

        let keep_operations_callback_alive: Rc<RefCell<Vec<KeepOperationAlive>>> = Rc::new(RefCell::new(Vec::new()));
        let real_worker = RealWorker::new(self.business, self.receiver, context.clone(),
        keep_operations_callback_alive.clone());
        // let real_worker = Rc::clone(&worker);
        let _io_event = mainloop.new_io_event(
            self.read_pipe.as_raw_fd(),
            libpulse_binding::mainloop::events::io::FlagSet::INPUT,
            Box::new(move |_io_ref,fd,_| {
                let mut buf = [0u8; 1];
                let _ = read(fd, &mut buf);

                real_worker.handle_pipe_event();
            })
        );

        loop{
            match  mainloop.iterate(true){
                IterateResult::Err(_) => {},
                IterateResult::Quit(_) =>{},
                IterateResult::Success(_) => {
                    keep_operations_callback_alive.borrow_mut().retain(|op| {
                        op.is_running()
                    });
                },   
            }
        }                
    }
}

pub struct Reply{
    pub request_id: RequestId,
    pub appcept: bool,
}


impl From<Reply> for business::MailBox{
    fn from(rep: Reply) -> Self {
        business::MailBox::Reply(rep)
    }
}



enum KeepOperationAlive{
    SinkOperation(Operation< dyn FnMut(ListResult<&SinkInfo<'_>>) + 'static>),
    ServerOperation(Operation<dyn FnMut(&ServerInfo<'_>) + 'static>),
    RequestOperation(Operation<dyn FnMut(bool) + 'static> ),
}

trait IsRunning {
    fn is_running(&self) -> bool;
}

impl IsRunning for KeepOperationAlive{
    fn is_running(&self) -> bool {
        match self {
            KeepOperationAlive::RequestOperation(op) => op.get_state() == State::Running,
            KeepOperationAlive::ServerOperation(op) => op.get_state() == State::Running,
            KeepOperationAlive::SinkOperation(op) => op.get_state() == State::Running,
        }
    }
}

struct RealWorker{
    business: Rc<RefCell<Sender<business::MailBox>>>,
    receiver: Receiver<MailBox>,
    context: Rc<RefCell<Context>>,
    keep_operations_callback_alive: Rc<RefCell<  Vec<KeepOperationAlive> >>,
}

impl RealWorker{
    fn new(
        business: Sender<business::MailBox>,
        receiver: Receiver<MailBox>,
        context: Rc<RefCell<Context>>,
        keep_operations_callback_alive: Rc<RefCell< Vec<KeepOperationAlive> >>,

    ) -> Self{
        Self { 
            business: Rc::new(RefCell::new(business)), 
            receiver, context, 
            keep_operations_callback_alive}
    }
    fn handle_pipe_event(&self){
        if let Ok(request) = self.receiver.recv(){
            match request {
                MailBox::InitRequest(init_request) => self.handle_init_request(init_request),
                MailBox::WatcherEvent(watcher_event) => self.handle_watcher_event(watcher_event),
                MailBox::Business(req) => self.handle_request(req),
                _ => {},
            }
        }
    }

    fn handle_request(&self, req: BusinessRequest){
        let request = req.request;
        match request {
            Request::Output(output_req) => self.handle_output_request(req.request_id,output_req),
        }
        // match req {
            
        // }
    } 



    fn handle_output_request(&self, req_id: RequestId, output_req: output::runtime::Request){
        let sender = self.business.clone();
        match output_req {
            output::runtime::Request::SET_DEFAULT(name) => {
                
            let op: Operation<dyn FnMut(bool) + 'static> = self.context.borrow_mut().set_default_sink(name.as_str(), move |res| {
                RealWorker::send_message_to_business(&sender, Reply{
                    request_id: req_id,
                    appcept: res
                });
            });
            self.keep_operations_callback_alive.borrow_mut().push(KeepOperationAlive::RequestOperation(op));

            },
            output::runtime::Request::SET_MUTE(index ) => {
                let op = self.context.borrow_mut().introspect().set_sink_mute_by_index(index, true, Some(Box::new(move |res |{
                    RealWorker::send_message_to_business(&sender, Reply{
                        request_id: req_id,
                        appcept: res
                    });
                })));
                self.keep_operations_callback_alive.borrow_mut().push(KeepOperationAlive::RequestOperation(op));
            }
            output::runtime::Request::SetUnmute(index) => {
                let op = self.context.borrow_mut().introspect().set_sink_mute_by_index(index, false, Some(Box::new(move |res |{
                    RealWorker::send_message_to_business(&sender, Reply{
                        request_id: req_id,
                        appcept: res
                    });
                })));
                self.keep_operations_callback_alive.borrow_mut().push(KeepOperationAlive::RequestOperation(op));
            }
            output::runtime::Request::SetVolume(index,channels_volume) => {
                let op = self.context.borrow_mut().introspect().set_sink_volume_by_index(index, &channels_volume, Some(Box::new(move |res |{
                    RealWorker::send_message_to_business(&sender, Reply{
                        request_id: req_id,
                        appcept: res
                    });
                })));
                self.keep_operations_callback_alive.borrow_mut().push(KeepOperationAlive::RequestOperation(op));
            },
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

    fn handle_watcher_event(&self, watcher_event: WatcherEvent){  
        match watcher_event {
            WatcherEvent::Output(event) => self.handle_output_event(event),
        }
    }

    fn handle_output_event(&self, event: OutputEvent){
        let sender = self.business.clone();
        type Event = crate::output::runtime::Event;
        match event {
            OutputEvent::Added(index_device) => {
                self.get_output_device_by_index(index_device,move|device_info|{
                    RealWorker::send_message_to_business(&sender, Event::ADDED(device_info));
                });
            },
            OutputEvent::DefaultChanged => {
                self.get_default_output_device(move|name| {
                    RealWorker::send_message_to_business(&sender,Event::DEFAULT_CHANGED(name));
                });
            },
            OutputEvent::Changed(index_device) => {
                 self.get_output_device_by_index(index_device,move|device_info: DeviceInfo|{
                    RealWorker::send_message_to_business(&sender, Event::OUTPUT_CHANGED(device_info));
                });
            },
        }
    }

    fn get_default_output_device<F>(&self, callback: F)
    where F: Fn(String) + 'static,
    {
        let op: Operation<dyn FnMut(&ServerInfo<'_>) + 'static> = self.context.borrow_mut().introspect().get_server_info(move |res| {
            
            let default_device_name: String = res.default_sink_name.as_ref().map(|cow| cow.to_string()).unwrap();
            callback(default_device_name);
        });

        self.keep_operations_callback_alive.borrow_mut().push(KeepOperationAlive::ServerOperation(op));
    }


    fn get_list_output_device<F>(&self, callback: F)
    where F: Fn(Vec<DeviceInfo>) + 'static,
    {
        let mut list_device: Vec<DeviceInfo> = Vec::new();
        let op = self.context.borrow_mut().introspect().get_sink_info_list(move |sinks|{
            match sinks{
                ListResult::Item(item) => {
                    list_device.push(item.into());
                }
                ListResult::End => {
                    let final_list = std::mem::take(&mut list_device);
                    callback(final_list);
                }
                _ => {},
            }
        });
        self.keep_operations_callback_alive.borrow_mut().push(KeepOperationAlive::SinkOperation(op));
    }

    //set_default_sink
    
    fn get_output_device_by_index<F>(&self, index: IndexDevice, callback: F)
    where F: Fn(DeviceInfo) + 'static
    {
        let op = self.context.borrow_mut().introspect().get_sink_info_by_index(index,move |sink|{
            if let ListResult::Item(item) = sink{
                callback(item.into());
            }
        });
        self.keep_operations_callback_alive.borrow_mut().push(KeepOperationAlive::SinkOperation(op));
    }

    fn send_message_to_business<T>(sender: &Rc<RefCell<Sender<business::MailBox>>>, message: T)
    where T: Into<business::MailBox>
    {
        sender.borrow().send(message.into()).ok();
    }
}




