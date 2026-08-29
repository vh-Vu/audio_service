use super::*;
use crate::output::output::IndexDevice;
use crate::playback_stream::playback_stream::{IndexPlaybackStream, PlaybackStream};
use std::cell::RefCell;
use std::rc::Rc;
use libpulse_binding::context::Context;
use libpulse_binding::volume::ChannelVolumes;

impl Worker{

    pub fn get_playback_streams_list<F>(&mut self,  context: Rc<RefCell<Context>>, callback: F)
    where F: Fn(Vec<PlaybackStream>) + 'static, 
    {
        let mut list: Vec<PlaybackStream> = Vec::new();
        let op = context.borrow_mut().introspect().get_sink_input_info_list(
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
        self.keep_operations_callback_alive.push(KeepOperationAlive::AppOperation(op));
        
    }
    pub fn get_sink_input_info<F>(&mut self, context: Rc<RefCell<Context>>,index: IndexPlaybackStream, callback: F)
    where F: Fn(Vec<PlaybackStream>) + 'static, 
    {
        let mut list: Vec<PlaybackStream> = Vec::new();
        let op = context.borrow_mut().introspect().get_sink_input_info(index, move |res| {
            match res {
                ListResult::Item(item) => list.push(item.into()),
                ListResult::End =>{
                    let final_list = std::mem::take(&mut list);
                    callback(final_list)
                },
                _ => {}   
            }
        });
        self.keep_operations_callback_alive.push(KeepOperationAlive::AppOperation(op));
    }

    pub fn set_mute_playback<F>(&mut self, context: Rc<RefCell<Context>>, index: IndexPlaybackStream, mute: bool , callback: F)
    where F: Fn(bool) + 'static
    {
        let op = context.borrow_mut().introspect().set_sink_input_mute(index, mute,Some(Box::new(move |res| {
            callback(res)
        })));
        self.keep_operations_callback_alive.push(KeepOperationAlive::RequestOperation(op));
    }

    pub fn set_volume_playback<F>(&mut self, context: Rc<RefCell<Context>>, index: IndexPlaybackStream, channels_volume: &ChannelVolumes , callback: F)
    where F: Fn(bool) + 'static
    {
        let op = context.borrow_mut().introspect().set_sink_input_volume(index, channels_volume,Some(Box::new(move |res| {
            callback(res)
        })));
        self.keep_operations_callback_alive.push(KeepOperationAlive::RequestOperation(op));
    }

    pub fn move_playback<F>(&mut self, context: Rc<RefCell<Context>>, index_pb: IndexPlaybackStream, index_device: IndexDevice , callback: F)
    where F: Fn(bool) + 'static
    {
        let op = context.borrow_mut().introspect().move_sink_input_by_index(index_pb, index_device,Some(Box::new(move |res| {
            callback(res)
        })));
        self.keep_operations_callback_alive.push(KeepOperationAlive::RequestOperation(op));
    }
}