
use crate::watcher::watcher::WatcherEvent::Output;
use crate::worker::worker;
use crate::output::output::IndexDevice;
pub enum OutputEvent {
    Changed(IndexDevice),
    Added(IndexDevice),
    DefaultChanged,
}

impl From<OutputEvent> for worker::MailBox {
    fn from(event: OutputEvent) -> Self {
        worker::MailBox::WatcherEvent(Output(event))
    }
}