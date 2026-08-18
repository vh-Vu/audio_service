use std::rc::Rc;
use std::cell::{RefCell};
use std::sync::mpsc::{Receiver, Sender};
use std::os::fd::RawFd;
use std::os::fd::AsRawFd;
use nix::unistd::read; 
use libpulse_binding::mainloop::standard::{Mainloop as StandardMainloop, IterateResult};
use libpulse_binding::mainloop::api::Mainloop;
use libpulse_binding::context::{Context, State as ContextState,FlagSet};
use libpulse_binding::context::subscribe::{Facility, InterestMaskSet};
use libpulse_binding::operation::Operation;
use libpulse_binding::context::introspect::{ClientInfo, ServerInfo, SinkInfo, SinkInputInfo};
use libpulse_binding::callbacks::ListResult;
use libpulse_binding::operation::State;
use colored::Colorize;
use crate::business::business::{self};
use crate::playback_stream::playback_stream::PlaybackStream;
use crate::protocol::bus_worker::*;
use crate::client::client;
use crate::{RequestId, output, playback_stream};
use crate::output::output::{Device, IndexDevice};
use crate::protocol::watcher_worker::*;
pub enum MailBox{
    InitRequest(InitRequest),
    Event(Event),
    Business(BusinessRequest),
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
                let mark = InterestMaskSet::SINK;
        context.subscribe(mark, |_| {});
        
       
        let context = Rc::new(RefCell::new(context));
        // let context_inner = context.clone();
        let keep_operations_callback_alive: Rc<RefCell<Vec<KeepOperationAlive>>> = Rc::new(RefCell::new(Vec::new()));
        // let sender = self.business.clone();
        let real_worker = RealWorker::new(self.business, self.receiver, context.clone(),
        keep_operations_callback_alive.clone());
        // let keep_operations_callback_alive_inner = keep_operations_callback_alive.clone();
        // context.borrow_mut().set_subscribe_callback(Some(Box::new(
        //     move |f,o,_i| {
        //         type OperationEvent = libpulse_binding::context::subscribe::Operation;
        //         type Event = crate::output::runtime::Event;
        //         // keep_operations_callback_alive_2;
        //         let s = sender.clone();
        //         let callback = move |name|{
        //             let _ = s.send( Event::DEFAULT_CHANGED(name).into());
        //         } ;
        //         if let Some(ff) = f{
        //             match ff {
        //                 Facility::Sink => {
        //                     if let Some(op) = o{
        //                         match op {
        //                             // let a = 
        //                             OperationEvent::Removed => {
                                       
        //                                 let op: Operation<dyn FnMut(&ServerInfo<'_>) + 'static> = context_inner.borrow_mut().introspect().get_server_info(move |res| {

        //                                         let default_device_name: String = res.default_sink_name.as_ref().map(|cow| cow.to_string()).unwrap();                                               
        //                                         callback(default_device_name)
                                                
        //                                 });
        //                                 keep_operations_callback_alive_inner.borrow_mut().push(KeepOperationAlive::ServerOperation(op));
        //                             }
        //                             _ => {

        //                                 //  let op = context_inner.borrow_mut().introspect().get_server_info(move |res| {
        //                                 //         let s = sender.clone();

        //                                 //         let default_device_name: String = res.default_sink_name.as_ref().map(|cow| cow.to_string()).unwrap();
        //                                 //         // callback(default_device_name);
        //                                 //         let callback = move |name: String|{
        //                                 //             let _ = s.send( Event::DEFAULT_CHANGED(name).into());

        //                                 //         } ;
        //                                 //         callback(default_device_name)
                                                
        //                                 // });
        //                                 // keep_operations_callback_alive_inner.borrow_mut().push(KeepOperationAlive::ServerOperation(op));
        //                             },
        //                         }
        //                     }
        //                     // RealWorker::sen
        //                 }   
        //                 _ => {},
        //             }
        //         }
        //     }
        // )));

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




enum KeepOperationAlive{
    SinkOperation(Operation< dyn FnMut(ListResult<&SinkInfo<'_>>) + 'static>),
    ServerOperation(Operation<dyn FnMut(&ServerInfo<'_>) + 'static>),
    RequestOperation(Operation<dyn FnMut(bool) + 'static> ),
    AppOperation(Operation<dyn FnMut(ListResult<&SinkInputInfo<'_>>) + 'static>),
    ClientOperation(Operation<dyn FnMut(ListResult<&ClientInfo<'_>>) + 'static>),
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
            KeepOperationAlive::AppOperation(op) => op.get_state() == State::Running,
            KeepOperationAlive::ClientOperation(op) => op.get_state() == State::Running,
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
            keep_operations_callback_alive
        }
    }
    fn handle_pipe_event(&self){
        if let Ok(request) = self.receiver.recv(){
            match request {
                MailBox::InitRequest(init_request) => self.handle_init_request(init_request),
                MailBox::Event(event) => self.handle_event(event),
                MailBox::Business(req) => self.handle_request(req),
            }
        }
        
    }

    fn handle_request(&self, req: BusinessRequest){
        let request = req.request;
        match request {
            Request::Output(output_req) => self.handle_output_request(req.request_id,output_req),
            Request::Playback(playback_req) => self.handle_playback_request(req.request_id,playback_req),
        }
    } 

    fn handle_playback_request(&self, req_id: RequestId, output_req: playback_stream::runtime::Request){
        type Request =  playback_stream::runtime::Request;
        let sender = self.business.clone();

        let request_callback = |sender: &Rc<RefCell<Sender<business::MailBox>>>,req_id,res| {
            RealWorker::send_message_to_business(sender, Reply::new(req_id,res))
        };
        let op = match output_req {
            Request::SetVolume(index,volume ) => {
                self.context.borrow_mut().introspect().set_sink_input_volume(index,&volume,Some(Box::new(move |res| {
                    request_callback(&sender,req_id,res)
                })))
            },
            Request::SetMute(index) => {
                self.context.borrow_mut().introspect().set_sink_input_mute(index,true,Some(Box::new(move |res| {
                    request_callback(&sender,req_id,res)
                })))
            },
            Request::SetUnMute(index) => {
                self.context.borrow_mut().introspect().set_sink_input_mute(index,false,Some(Box::new(move |res| {
                    request_callback(&sender,req_id,res)
                })))
            },
        };
        self.keep_operations_callback_alive.borrow_mut().push(KeepOperationAlive::RequestOperation(op));
    }

    fn handle_output_request(&self, req_id: RequestId, output_req: output::runtime::Request){
        let sender = self.business.clone();
        type Reply = crate::protocol::bus_worker::Reply;
        let request_callback = |sender: &Rc<RefCell<Sender<business::MailBox>>>,req_id,res| {
            RealWorker::send_message_to_business(sender, Reply::new(req_id,res))
        };
        type Request = output::runtime::Request;
        let op = match output_req {
            Request::SetDefault(name) => {
                self.context.borrow_mut().set_default_sink(name.as_str(), move |res| {
                    request_callback(&sender,req_id,res)
                })
            },
            Request::SetMute(index ) => {
                self.context.borrow_mut().introspect().set_sink_mute_by_index(index, true, 
                    Some(Box::new(move |res | request_callback(&sender,req_id,res))
                ))
            }
            Request::SetUnmute(index) => {
                self.context.borrow_mut().introspect().set_sink_mute_by_index(index, false, 
                Some(Box::new(move |res | request_callback(&sender,req_id,res)))
            )
            }
            Request::SetVolume(index,channels_volume) => {
                self.context.borrow_mut().introspect().set_sink_volume_by_index(index, &channels_volume, 
                    Some(Box::new(move |res | request_callback(&sender,req_id,res)))
                )
            },
        };

        self.keep_operations_callback_alive.borrow_mut().push(KeepOperationAlive::RequestOperation(op));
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
            InitRequest::GetPlaybackStreamList => self.test(),
            InitRequest::GetClientsUsingOutputList => {
                let callback = move|message:Vec<client::Client>|{
                    RealWorker::send_message_to_business(&sender, InitResponse::ListClientUsingOutput(message));
                };
                let mut list: Vec<client::Client> = Vec::new();
                let op = self.context.borrow_mut().introspect().get_client_info_list(move |res|{
                    match res {
                        ListResult::Item(item) => list.push(item.into()),
                        ListResult::End =>{
                            let final_list = std::mem::take(&mut list);
                            callback(final_list)
                        },
                        _ => {}
                    }
                });
                self.keep_operations_callback_alive.borrow_mut().push(KeepOperationAlive::ClientOperation(op));
            }
        }
    }

    fn handle_event(&self, watcher_event: Event){  
        match watcher_event {
            Event::Output(event) => self.handle_output_event(event),
            Event::ClientAdded(index) => {
                let sender = self.business.clone();
                let callback = move|message:Vec<client::Client>|{
                    RealWorker::send_message_to_business(&sender, client::Event::Added(message));
                };
                let mut list: Vec<client::Client> = Vec::new();
                let op = self.context.borrow_mut().introspect().get_client_info(index,move|res|{
                    match res {
                        ListResult::Item(item) => list.push(item.into()),
                        ListResult::End =>{
                            let final_list = std::mem::take(&mut list);
                            callback(final_list)
                        },
                        _ => {}
                    }
                });
                self.keep_operations_callback_alive.borrow_mut().push(KeepOperationAlive::ClientOperation(op));},
            Event::PlaybackAdded(index) => {
                let sender = self.business.clone();
                let callback = move|message:Vec<PlaybackStream>|{
                    RealWorker::send_message_to_business(&sender, playback_stream::playback_stream::Event::Added(message));
                };
                let mut list: Vec<PlaybackStream> = Vec::new();
                let op = self.context.borrow_mut().introspect().get_sink_input_info(index, move |res| {
                    match res {
                        ListResult::Item(item) => list.push(item.into()),
                        ListResult::End =>{
                            let final_list = std::mem::take(&mut list);
                            callback(final_list)
                        },
                        _ => {}   
                    }
                });
                self.keep_operations_callback_alive.borrow_mut().push(KeepOperationAlive::AppOperation(op));
            },
            Event::PlaybackChanged(index) => {
                let sender = self.business.clone();
                let callback = move|message:Vec<PlaybackStream>|{
                    RealWorker::send_message_to_business(&sender, playback_stream::playback_stream::Event::Update(message));
                };
                let mut list: Vec<PlaybackStream> = Vec::new();
                let op = self.context.borrow_mut().introspect().get_sink_input_info(index, move |res| {
                    match res {
                        ListResult::Item(item) => list.push(item.into()),
                        ListResult::End =>{
                            let final_list = std::mem::take(&mut list);
                            callback(final_list)
                        },
                        _ => {}   
                    }
                });
                self.keep_operations_callback_alive.borrow_mut().push(KeepOperationAlive::AppOperation(op));
            }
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
                self.get_output_device_by_index(index_device,move|device_info: Device|{
                    RealWorker::send_message_to_business(&sender, Event::OUTPUT_CHANGED(device_info));
                });
            },
        }
    }

    fn test(&self){
        let mut list: Vec<PlaybackStream> = Vec::new();
        let sender = self.business.clone();
        let callback = move|message:Vec<PlaybackStream>|{
            RealWorker::send_message_to_business(&sender, InitResponse::ListPlaybackStream(message));
        };
        let op = self.context.borrow_mut().introspect().get_sink_input_info_list(
            move |res|{
                match res{
                    ListResult::Item(item) => {
                        list.push(item.into());
                    },
                    ListResult::End => {
                        let final_list = std::mem::take(&mut list);
                        callback(final_list)
                    },
                    _ => {},
                }
                
            },
        );
        self.keep_operations_callback_alive.borrow_mut().push(KeepOperationAlive::AppOperation(op));
        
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
    where F: Fn(Vec<Device>) + 'static,
    {
        let mut list_device: Vec<Device> = Vec::new();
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

    
    fn get_output_device_by_index<F>(&self, index: IndexDevice, callback: F)
    where F: Fn(Device) + 'static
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
        let _ = sender.borrow().send(message.into());
    }
}




