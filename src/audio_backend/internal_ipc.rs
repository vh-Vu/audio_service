use crate::client::client::IndexClient;
use crate::playback_stream::playback_stream::IndexPlaybackStream;
use crate::audio_backend::audio_backend;
use crate::output::output::IndexDevice;
#[derive(Debug)]
pub enum OutputEvent {
    Changed(IndexDevice),
    Added(IndexDevice),
    DefaultChanged,
}


#[derive(Debug)]
pub enum Event{
    Output(OutputEvent),
    ClientAdded(IndexClient),
    PlaybackAdded(IndexPlaybackStream),
    PlaybackChanged(IndexPlaybackStream),
}

impl From<Event> for audio_backend::MailBox {
    fn from(event: Event) -> Self {
        audio_backend::MailBox::Event(event)
    }
}


impl From<OutputEvent> for audio_backend::MailBox {
    fn from(event: OutputEvent) -> Self {
        audio_backend::MailBox::Event(Event::Output(event))
    }
}
