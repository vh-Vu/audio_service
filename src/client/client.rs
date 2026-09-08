use libpulse_binding::context::introspect::ClientInfo;

use crate::{business::business};

pub type IndexClient = u32;

#[derive(Debug)]
pub enum Event{
    Remove(IndexClient),
    Added(Vec<Client>),
}

#[derive(Debug)]
pub struct Client{
    pub index: IndexClient,
    pub name: String,
}



impl<'a> From<& 'a ClientInfo <'a>> for Client {
    fn from(client_info: &ClientInfo) -> Self {

        Self { index: client_info.index, name: client_info.name.as_ref().map(|cow| cow.to_string()).unwrap_or("".to_string()) }
    }
}

impl From<Event> for  business::MailBox {
    fn from(event: Event) -> business::MailBox {
        business::MailBox::Event(business::Event::Client(event))
    }
}