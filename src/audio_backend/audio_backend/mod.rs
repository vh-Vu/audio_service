pub mod audio_backend;
mod init;
mod event;
mod request;
mod monitor; 
use crate::protocol::bus_worker::*;
use crate::protocol::watcher_worker::*;


pub enum MailBox{
    InitRequest(InitRequest),
    Event(Event),
    Business(BusinessRequest),
    Monitor(MonitorRequest)
}


// pub fn send_message_to_business<T>(sender: Sender<business::MailBox>, message: T)
// where T: Into<business::MailBox>
// {
//     let _ = sender.send(message.into());
// }