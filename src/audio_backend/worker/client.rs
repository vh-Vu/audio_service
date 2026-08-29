
use super::*;
use std::cell::RefCell;
use std::rc::Rc;
use libpulse_binding::context::Context;
use crate::client::client::{Client, IndexClient};

impl Worker{

    pub fn get_clients_list<F>(&mut self,  context: Rc<RefCell<Context>>, callback: F)
    where F: Fn(Vec<Client>) + 'static, {
        let mut list: Vec<Client> = Vec::new();
        let op = context.borrow_mut().introspect().get_client_info_list(move |res|{
            match res {
                ListResult::Item(item) => list.push(item.into()),
                ListResult::End =>{
                    let final_list = std::mem::take(&mut list);
                    callback(final_list)
                },
                _ => {}
            }
        });
        self.keep_operations_callback_alive.push(KeepOperationAlive::ClientOperation(op));
    }
    
    pub fn get_client_info<F>(&mut self, context: Rc<RefCell<Context>>,index: IndexClient, callback: F)
    where F: Fn(Vec<Client>) + 'static, {
        let mut list: Vec<client::Client> = Vec::new();
        let op = context.borrow_mut().introspect().get_client_info(index,move|res|{
            match res {
                ListResult::Item(item) => list.push(item.into()),
                ListResult::End =>{
                    let final_list = std::mem::take(&mut list);
                    callback(final_list)
                },
                _ => {}
            }
        });
        self.keep_operations_callback_alive.push(KeepOperationAlive::ClientOperation(op));
    }
}