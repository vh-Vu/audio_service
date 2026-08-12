
use crate::client::client::IndexClient;
use crate::playback_stream::playback_stream::IndexPlaybackStream;
use crate::worker::worker;
use crate::output::output::IndexDevice;
pub enum OutputEvent {
    Changed(IndexDevice),
    Added(IndexDevice),
    DefaultChanged,
}



impl From<OutputEvent> for worker::MailBox {
    fn from(event: OutputEvent) -> Self {
        worker::MailBox::Event(Event::Output(event))
    }
}
pub enum Event{
    Output(OutputEvent),
    ClientAdded(IndexClient),
    PlaybackAdded(IndexPlaybackStream),
    PlaybackChanged(IndexPlaybackStream),
}

impl From<Event> for worker::MailBox {
    fn from(event: Event) -> Self {
        worker::MailBox::Event(event)
    }
}

