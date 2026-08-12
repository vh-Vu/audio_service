use crate::{client::client::IndexClient, output::output::IndexDevice};
use crate::business::business;
use libpulse_binding::{context::introspect::SinkInputInfo, volume::ChannelVolumes};

pub type IndexPlaybackStream = u32;


#[derive(Debug)]
pub struct PlaybackStream{
    pub index: IndexPlaybackStream,
    pub sink: IndexDevice,
    pub client: IndexClient,
    pub mute: bool,
    pub name: String,
    pub volume: ChannelVolumes,
}


impl<'a> From<&'a SinkInputInfo<'a>> for PlaybackStream {
    fn from(sink_input_info:&'a SinkInputInfo<'a>) -> Self {
        PlaybackStream {
            index: sink_input_info.index,
            mute: sink_input_info.mute,
            volume: sink_input_info.volume,
            sink: sink_input_info.sink,
            client: sink_input_info.client.unwrap_or(0),
            name: sink_input_info.name.as_ref().map(|cow| cow.to_string()).unwrap_or("".to_string()),
        }
    }
}


pub enum Event{
    Remove(IndexDevice),
    Added(Vec<PlaybackStream>),
    Update(Vec<PlaybackStream>)
}


impl From<Event> for  business::MailBox {
    fn from(event: Event) -> business::MailBox {
        business::MailBox::Event(business::Event::PlaybackStream(event))
    }
}