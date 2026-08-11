use libpulse_binding::context::introspect::ClientInfo;

use crate::{business::business, client::client::Event::Added};

pub type IndexClient = u32;

pub enum Event{
    Remove(IndexClient),
    Added(Vec<Client>),
}

pub struct Client{
    pub index: IndexClient,
    pub name: String,
}

impl Client {
    pub fn new(index: IndexClient, name: String) -> Self{
        Self { index, name }
    }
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