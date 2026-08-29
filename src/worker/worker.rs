use std::ops::{Deref, DerefMut};
use std::rc::Rc;
use std::cell::{RefCell};
use std::sync::mpsc::{Receiver, Sender};
use std::os::fd::RawFd;
use std::os::fd::AsRawFd;
use libpulse_binding::stream::{PeekResult, Stream};
use nix::unistd::read; 
use libpulse_binding::mainloop::standard::{Mainloop as StandardMainloop, IterateResult};
use libpulse_binding::mainloop::api::Mainloop;
use libpulse_binding::context::{Context, State as ContextState,FlagSet};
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
use libpulse_binding::context::subscribe::{Facility,InterestMaskSet};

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
        let context = Rc::new(RefCell::new(context));
        // let context_inner = context.clone();
        let keep_operations_callback_alive: Rc<RefCell<Vec<KeepOperationAlive>>> = Rc::new(RefCell::new(Vec::new()));
        // let sender = self.business.clone();
        let mut real_worker = RealWorker::new(self.business, self.receiver, context.clone(),keep_operations_callback_alive.clone());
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
        //                 Facility::SinkInput => {
        //                     println!("from sinkinput")
        //                 }
        //                 _ => {},
        //             }
        //         }
        //     }
        // )));
        // let mask = InterestMaskSet::SINK_INPUT;
        // context.borrow_mut().subscribe(mask, |_|{});
        // let a = mainloop;
        let _io_event = mainloop.new_io_event(
            self.read_pipe.as_raw_fd(),
            libpulse_binding::mainloop::events::io::FlagSet::INPUT,
            Box::new(move |_io_ref,fd,_| {
                let mut buf = [0u8; 1];
                let _ = read(fd, &mut buf);

                real_worker.handle_pipe_event();
            })
        );
        // io_event(&mut mainloop,self.read_pipe,self.receiver);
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

    keep_stream_alive: Vec<Stream>,
    dd: bool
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
            keep_operations_callback_alive,
            keep_stream_alive: Vec::new(),
            dd: false
        }
    }
    fn handle_pipe_event(&mut self){
        if let Ok(request) = self.receiver.recv(){
            match request {
                MailBox::InitRequest(init_request) => self.handle_init_request(init_request),
                MailBox::Event(event) => self.handle_event(event),
                MailBox::Business(req) => self.handle_request(req),
            }
        }
        
    }

    fn handle_request(&mut self, req: BusinessRequest){
        let request = req.request;
        match request {
            Request::Output(output_req) => self.handle_output_request(req.request_id,output_req),
            Request::Playback(playback_req) => self.handle_playback_request(req.request_id,playback_req),
        }
    } 

    fn handle_playback_request(&mut self, req_id: RequestId, output_req: playback_stream::runtime::Request){
        type Request =  playback_stream::runtime::Request;
        let sender = self.business.clone();

        let request_callback = |sender: &Rc<RefCell<Sender<business::MailBox>>>,req_id,res| {
            RealWorker::send_message_to_business(sender, Reply::new(req_id,res))
        };
        let op = match output_req {
            Request::SetVolume(index,volume ) => {
                let mut a = &mut self.context.borrow_mut();
                if !self.dd {
                    let spec = Spec {
                        format: Format::F32le,
                        rate: 2, // 30Hz: PulseAudio sẽ tính đỉnh và gửi dữ liệu 30 lần/giây
                        channels: 2,
                    };
                    let mut stream = Stream::new( a, "My Peak Meter", &spec, None)
                    .expect("Failed to create stream");
                    use libpulse_binding::sample::{Spec,Format};
                    // let mut s = Rc::new(RefCell::new(stream));
                    // Dùng con trỏ thô trỏ vào stream để callback truy cập trực tiếp
                    stream.set_monitor_stream(index);
                    self.keep_stream_alive.push(stream);

                    let pinned_stream = self.keep_stream_alive.last_mut().unwrap();
                    // pinned_stream
                    let stream_ptr: *mut Stream = pinned_stream;
                    // let stream_ptr: *mut Stream = &mut stream;
                    // 2. Callback xử lý Peak
                    pinned_stream.set_read_callback(Some(Box::new(move |_length: usize| {
                    let s = unsafe { &mut *stream_ptr };
                    
                    match s.peek() {
                        Ok(PeekResult::Data(slice)) => {
                            if slice.len() >= 4 {
                                let bytes: [u8; 4] = slice[..4].try_into().unwrap();
                                let peak_val = f32::from_le_bytes(bytes);
                                let normalized_peak = peak_val.abs().clamp(0.0, 1.0);
                                
                                println!("peak : {:.4}", normalized_peak);
                            }
                            // BẮT BUỘC: Xóa dữ liệu vừa đọc khỏi buffer
                            let _ = s.discard();
                        }
                        Ok(PeekResult::Hole(_)) => {
                            // Drop cả Hole fragment để giải phóng buffer
                            let _ = s.discard();
                        }
                        Ok(PeekResult::Empty) => {}
                        Err(e) => {
                            eprintln!("Lỗi peek: {:?}", e);
                        }
                    }
                    })));
                            use libpulse_binding::def::{BufferAttr};

                    let attr = BufferAttr {
                        maxlength: u32::MAX,
                        tlength: u32::MAX,
                        prebuf: u32::MAX,
                        minreq: u32::MAX,
                        fragsize: 4, // 4 bytes = 1 peak frame ở f32 mono
                    };
                    //         // 3. Gọi connect_record để THU DỮ LIỆU PEAK từ Tai nghe/Loa mặc định
                    //         //alsa_output.usb-MOONDROP_MOONDROP_Dawn_Pro_MOONDROP_Dawn_Pro-00.pro-output-0
                    pinned_stream.connect_record(
                        None,
                        // Some("bluez_output.E8_26_CF_50_25_5A.1.monitor"), // Truyền None nếu muốn PA tự chọn, hoặc tên monitor
                        Some(&attr),                            // attr: để None dùng mặc định
                        libpulse_binding::stream::FlagSet::PEAK_DETECT | libpulse_binding::stream::FlagSet::ADJUST_LATENCY, // flags: BẮT BUỘC CÓ PEAK_DETECT
                    ).expect("Failed to connect record");


                }else{
                    self.keep_stream_alive.clear();
                }
                self.dd = !self.dd; 
                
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
            Request::MovePlayback(index_pb,index_device ) => {
                self.context.borrow_mut().introspect().move_sink_input_by_index(index_pb,index_device,Some(Box::new(move |res| {
                    request_callback(&sender,req_id,res)
                })))
            },
        };
        self.keep_operations_callback_alive.borrow_mut().push(KeepOperationAlive::RequestOperation(op));
    }

    fn handle_output_request(&mut self, req_id: RequestId, output_req: output::runtime::Request){
        let sender = self.business.clone();
        type Reply = crate::protocol::bus_worker::Reply;
        let request_callback = |sender: &Rc<RefCell<Sender<business::MailBox>>>,req_id,res| {
            RealWorker::send_message_to_business(sender, Reply::new(req_id,res))
        };
        type Request = output::runtime::Request;
        let op = match output_req {
            Request::SetDefault(name) => {
                //
                let spec = Spec {
                    format: Format::F32le,
                    rate: 4, // 30Hz: PulseAudio sẽ tính đỉnh và gửi dữ liệu 30 lần/giây
                    channels: 2,
                };
                let stream = Stream::new(&mut self.context.borrow_mut(), "My Peak Meter", &spec, None)
                .expect("Failed to create stream");
                use libpulse_binding::sample::{Spec,Format};
                // let mut s = Rc::new(RefCell::new(stream));
                // Dùng con trỏ thô trỏ vào stream để callback truy cập trực tiếp
                self.keep_stream_alive.push(stream);

// 3. LẤY CON TRỎ TỪ TRONG VEC SAU ĐÓ MỚI SET CALLBACK
                let pinned_stream = self.keep_stream_alive.last_mut().unwrap();
                let stream_ptr: *mut Stream = pinned_stream;
                // let stream_ptr: *mut Stream = &mut stream;
                // 2. Callback xử lý Peak
                pinned_stream.set_read_callback(Some(Box::new(move |_length: usize| {
                let s = unsafe { &mut *stream_ptr };
                
                match s.peek() {
                    Ok(PeekResult::Data(slice)) => {
                        if slice.len() >= 4 {
                            let bytes: [u8; 4] = slice[..4].try_into().unwrap();
                            let peak_val = f32::from_le_bytes(bytes);
                            let normalized_peak = peak_val.abs().clamp(0.0, 1.0);
                            
                            println!("peak : {:.4}", normalized_peak);
                        }
                        // BẮT BUỘC: Xóa dữ liệu vừa đọc khỏi buffer
                        let _ = s.discard();
                    }
                    Ok(PeekResult::Hole(_)) => {
                        // Drop cả Hole fragment để giải phóng buffer
                        let _ = s.discard();
                    }
                    Ok(PeekResult::Empty) => {}
                    Err(e) => {
                        eprintln!("Lỗi peek: {:?}", e);
                    }
                }
                })));
                        use libpulse_binding::def::{BufferAttr};

                let attr = BufferAttr {
                    maxlength: u32::MAX,
                    tlength: u32::MAX,
                    prebuf: u32::MAX,
                    minreq: u32::MAX,
                    fragsize: 4, 
                };
                //         // 3. Gọi connect_record để THU DỮ LIỆU PEAK từ Tai nghe/Loa mặc định
                //         //alsa_output.usb-MOONDROP_MOONDROP_Dawn_Pro_MOONDROP_Dawn_Pro-00.pro-output-0
                let mut rr = name.clone();
                rr += ".monitor";
                println!("{}", rr);
                pinned_stream.connect_record(
                    Some ("alsa_output.usb-MOONDROP_MOONDROP_Dawn_Pro_MOONDROP_Dawn_Pro-00.pro-output-0.monitor"),
                    // Some("bluez_output.E8_26_CF_50_25_5A.1.monitor"), // Truyền None nếu muốn PA tự chọn, hoặc tên monitor
                    Some(&attr),                            // attr: để None dùng mặc định
                    libpulse_binding::stream::FlagSet::PEAK_DETECT | libpulse_binding::stream::FlagSet::ADJUST_LATENCY, // flags: BẮT BUỘC CÓ PEAK_DETECT
                ).expect("Failed to connect record");
                // self.keep_stream_alive.push(stream);
                // self.keep_pointer_alive.push(stream_ptr);
                //
                                println!("text");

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
            InitRequest::GetPlaybackStreamList => self.get_playback_streams_list(),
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

    fn get_playback_streams_list(&self){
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
    // fn listen
}






/*
let spec = Spec {
                    format: Format::F32le,
                    rate: 5, // 30Hz: PulseAudio sẽ tính đỉnh và gửi dữ liệu 30 lần/giây
                    channels: 2,
        };
        let mut stream = Stream::new(&mut context, "My Peak Meter", &spec, None)
        .expect("Failed to create stream");
        use libpulse_binding::sample::{Spec,Format};

// Dùng con trỏ thô trỏ vào stream để callback truy cập trực tiếp
        let stream_ptr: *mut Stream = &mut stream;

        // 2. Callback xử lý Peak
        stream.set_read_callback(Some(Box::new(move |_length: usize| {
        let s = unsafe { &mut *stream_ptr };

        match s.peek() {
            Ok(PeekResult::Data(slice)) => {
                if slice.len() >= 4 {
                    let bytes: [u8; 4] = slice[..4].try_into().unwrap();
                    let peak_val = f32::from_le_bytes(bytes);
                    let normalized_peak = peak_val.abs().clamp(0.0, 1.0);
                    
                    println!("peak honor: {:.4}", normalized_peak);
                }
                // BẮT BUỘC: Xóa dữ liệu vừa đọc khỏi buffer
                let _ = s.discard();
            }
            Ok(PeekResult::Hole(_)) => {
                // Drop cả Hole fragment để giải phóng buffer
                let _ = s.discard();
            }
            Ok(PeekResult::Empty) => {}
            Err(e) => {
                eprintln!("Lỗi peek: {:?}", e);
            }
        }
        })));
                use libpulse_binding::def::{BufferAttr};

        let attr = BufferAttr {
            maxlength: u32::MAX,
            tlength: u32::MAX,
            prebuf: u32::MAX,
            minreq: u32::MAX,
            fragsize: 4, // 4 bytes = 1 peak frame ở f32 mono
        };
//         // 3. Gọi connect_record để THU DỮ LIỆU PEAK từ Tai nghe/Loa mặc định
//         //alsa_output.usb-MOONDROP_MOONDROP_Dawn_Pro_MOONDROP_Dawn_Pro-00.pro-output-0
        stream.connect_record(
            Some("bluez_output.E8_26_CF_50_25_5A.1.monitor"), // Truyền None nếu muốn PA tự chọn, hoặc tên monitor
            Some(&attr),                            // attr: để None dùng mặc định
            libpulse_binding::stream::FlagSet::PEAK_DETECT | libpulse_binding::stream::FlagSet::ADJUST_LATENCY, // flags: BẮT BUỘC CÓ PEAK_DETECT
        ).expect("Failed to connect record"); 
    
    */