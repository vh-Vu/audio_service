use libpulse_binding::{context::{Context}, stream::{PeekResult, Stream}};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use libpulse_binding::sample::{Spec,Format};
use libpulse_binding::def::{BufferAttr};
use std::sync::mpsc::Sender;
use crate::{business::business, output::output::IndexDevice, playback_stream::playback_stream::IndexPlaybackStream};


pub struct StreamPeak{
    keep_stream_alive: HashMap<u32,Rc<RefCell<Stream>>>,
}

impl StreamPeak{
    pub fn new() -> Self{
        Self{ keep_stream_alive: HashMap::new()}
    }

    pub fn unsubscribe_all_streams(&mut self){
        for (id,stream) in self.keep_stream_alive.drain(){
            stream.borrow_mut().set_read_callback(None);
            let _ = stream.borrow_mut().disconnect();
        }
    }
    pub fn unsubscribe_a_stream(&mut self, index: u32){
        if let Some(stream) = self.keep_stream_alive.remove(&index){
            stream.borrow_mut().set_read_callback(None);
            let _ = stream.borrow_mut().disconnect();
        }
    }

    pub fn subscribe_a_playback(&mut self,context: Rc<RefCell<Context>>, index_playback: IndexPlaybackStream, sender: Sender<business::MailBox>){
        let spec = Spec {
            format: Format::F32le,
            rate: 8,
            channels: 1,
        };
        let stream = Stream::new(&mut context.borrow_mut(), format!("stream playback_id {}",index_playback).as_str(), &spec, None).expect("Failed to create stream");
        let stream = Rc::new(RefCell::new(stream));
        let _ = stream.borrow_mut().set_monitor_stream(index_playback);
        let s = stream.clone();
        stream.borrow_mut().set_read_callback(Some(Box::new(move |_| {
            let mut st = s.borrow_mut();
            match st.peek(){
                Ok(PeekResult::Data(slice)) => {
                    if slice.len() >= 4 {
                        let bytes: [u8; 4] = slice[..4].try_into().unwrap();
                        let peak_val = f32::from_le_bytes(bytes);
                        let normalized_peak = peak_val.abs().clamp(0.0, 1.0);
                        let _ = sender.send(business::MailBox::Event(business::Event::VU(1, index_playback, normalized_peak)));
                        
                    }
                    let _ = st.discard();
                }
                Ok(PeekResult::Hole(_)) => {
                    let _ = st.discard();
                }
                Ok(PeekResult::Empty) => {}
                Err(e) => {
                    eprintln!("Lỗi peek: {:?}", e);
                }
            }
        })));

        let attr = BufferAttr {
            maxlength: u32::MAX,
            tlength: u32::MAX,
            prebuf: u32::MAX,
            minreq: u32::MAX,
            fragsize: 4, 
        };
        stream.borrow_mut().connect_record(
            None,
            Some(&attr),                         
            libpulse_binding::stream::FlagSet::PEAK_DETECT | libpulse_binding::stream::FlagSet::ADJUST_LATENCY,
        ).expect("Failed to connect record");
        self.keep_stream_alive.insert(index_playback,stream);

    }

    

    pub fn subscribe_playbacks(&mut self, context: Rc<RefCell<Context>>, playbacks: Vec<IndexPlaybackStream>, sender: Sender<business::MailBox>){
        for playback_index in playbacks{
            self.subscribe_a_playback(context.clone(), playback_index, sender.clone());
        }
    }


    pub fn subscribe_an_output(&mut self,context: Rc<RefCell<Context>>, index_device: IndexDevice, name: &str, sender: Sender<business::MailBox>){
        let spec = Spec {
            format: Format::F32le,
            rate: 8,
            channels: 1,
        };
        let stream = Stream::new(&mut context.borrow_mut(), format!("stream output {}",index_device).as_str(), &spec, None).expect("Failed to create stream");
        let stream = Rc::new(RefCell::new(stream));
        // let _ = stream.borrow_mut().set_monitor_stream(index_playback);
        let s = stream.clone();
        stream.borrow_mut().set_read_callback(Some(Box::new(move |_| {
            let mut st = s.borrow_mut();
            match st.peek(){
                Ok(PeekResult::Data(slice)) => {
                    if slice.len() >= 4 {
                        let bytes: [u8; 4] = slice[..4].try_into().unwrap();
                        let peak_val = f32::from_le_bytes(bytes);
                        let normalized_peak = peak_val.abs().clamp(0.0, 1.0);
                        let _ = sender.send(business::MailBox::Event(business::Event::VU(0, index_device, normalized_peak)));
                    }
                    let _ = st.discard();
                }
                Ok(PeekResult::Hole(_)) => {
                    let _ = st.discard();
                }
                Ok(PeekResult::Empty) => {}
                Err(e) => {
                    eprintln!("Lỗi peek: {:?}", e);
                }
            }
        })));

        let attr = BufferAttr {
            maxlength: u32::MAX,
            tlength: u32::MAX,
            prebuf: u32::MAX,
            minreq: u32::MAX,
            fragsize: 4, 
        };
        let monitor = format!("{}.monitor", name);
        stream.borrow_mut().connect_record(
            Some(&monitor),
            Some(&attr),                         
            libpulse_binding::stream::FlagSet::PEAK_DETECT | libpulse_binding::stream::FlagSet::ADJUST_LATENCY,
        ).expect("Failed to connect record");
        self.keep_stream_alive.insert(index_device,stream);

    }
    pub fn subscribe_outputs(&mut self, outputs: Vec<(IndexDevice,String)>, context: Rc<RefCell<Context>>, sender: Sender<business::MailBox>){
        for (index,name) in outputs{
            self.subscribe_an_output(context.clone(), index, name.as_str(),sender.clone());
        }
    }
}
