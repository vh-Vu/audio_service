pub mod audio_backend;
mod init;
mod event;
mod request;
mod monitor; 
use crate::protocol::bus_abe::*;
use super::internal_ipc::Event;

#[derive(Debug)]
pub enum MailBox{
    InitRequest(InitRequest),
    Event(Event),
    Business(BusinessRequest),
    Monitor(MonitorRequest)
}
