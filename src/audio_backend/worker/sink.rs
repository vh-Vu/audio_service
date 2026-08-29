use super::*;
use std::cell::RefCell;
use std::rc::Rc;
use libpulse_binding::context::Context;
use libpulse_binding::volume::ChannelVolumes;
use crate::output::output::{Device, IndexDevice};
use libpulse_binding::callbacks::ListResult;
use libpulse_binding::operation::Operation;
use libpulse_binding::context::introspect::ServerInfo;


impl Worker{
    pub fn get_default_output_device<F>(&mut self,context: Rc<RefCell<Context>>, callback: F)
    where F: Fn(String) + 'static,
    {
        let op: Operation<dyn FnMut(&ServerInfo<'_>) + 'static> = context.borrow_mut().introspect().get_server_info(move |res| {
            let default_device_name: String = res.default_sink_name.as_ref().map(|cow| cow.to_string()).unwrap();
            callback(default_device_name);
        });
        
        self.keep_operations_callback_alive.push(KeepOperationAlive::ServerOperation(op));
    }

    pub fn get_list_output_device<F>(&mut self, context: Rc<RefCell<Context>>, callback: F)
    where F: Fn(Vec<Device>) + 'static,
    {
        let mut list_device: Vec<Device> = Vec::new();
        let op = context.borrow_mut().introspect().get_sink_info_list(move |sinks|{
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
        self.keep_operations_callback_alive.push(KeepOperationAlive::SinkOperation(op));
    }
    pub fn get_output_device_by_index<F>(&mut self, context: Rc<RefCell<Context>>, index: IndexDevice, callback: F)
    where F: Fn(Device) + 'static
    {
        let op = context.borrow_mut().introspect().get_sink_info_by_index(index,move |sink|{
            if let ListResult::Item(item) = sink{
                callback(item.into());
            }
        });
        self.keep_operations_callback_alive.push(KeepOperationAlive::SinkOperation(op));
    }

    pub fn set_default_output_device<F>(&mut self, context: Rc<RefCell<Context>>, name: &str, callback: F)
    where F: Fn(bool) + 'static
    {
        let op = context.borrow_mut().set_default_sink(name, move |res| {
            callback(res)
        });
        self.keep_operations_callback_alive.push(KeepOperationAlive::RequestOperation(op));
    }
    
    pub fn set_mute_output_device<F>(&mut self, context: Rc<RefCell<Context>>, index: IndexDevice, mute: bool , callback: F)
    where F: Fn(bool) + 'static
    {
        let op = context.borrow_mut().introspect().set_sink_mute_by_index(index, mute,Some(Box::new(move |res| {
            callback(res)
        })));
        self.keep_operations_callback_alive.push(KeepOperationAlive::RequestOperation(op));
    }
    
    pub fn set_volume_output_device<F>(&mut self, context: Rc<RefCell<Context>>, index: IndexDevice, channels_volume: &ChannelVolumes , callback: F)
    where F: Fn(bool) + 'static
    {
        let op = context.borrow_mut().introspect().set_sink_volume_by_index(index, channels_volume,Some(Box::new(move |res| {
            callback(res)
        })));
        self.keep_operations_callback_alive.push(KeepOperationAlive::RequestOperation(op));
    }
}