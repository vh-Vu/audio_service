
use super::audio_backend::AudioBackend;
use crate::playback_stream::playback_stream;
use crate::client::client;
use super::super::internal_ipc::{Event,OutputEvent};
impl AudioBackend{
    pub fn handle_event(&mut self, event: Event){
        let sender = self.business.clone();
        let ctx = self.context.clone();
        match event{
            Event::ClientAdded(client_index) => {
                self.worker.get_client_info(ctx,client_index, move|res|{
                    let _ = sender.send(client::Event::Added(res).into());
                });
            },
            Event::PlaybackAdded(playback_stream_index) => {
                self.worker.get_sink_input_info(ctx, playback_stream_index, move|res|{
                    let _ = sender.send(playback_stream::Event::Added(res).into());
                });
            },
            Event::PlaybackChanged(playback_stream_index) => {
                self.worker.get_sink_input_info(ctx, playback_stream_index, move|res|{
                    let _ = sender.send(playback_stream::Event::Update(res).into());
                });
            },
            Event::Output(output_event) => {
                type Event = crate::output::runtime::Event;
                match output_event {
                    OutputEvent::Added(index_device) => {
                        self.worker.get_output_device_by_index(ctx,index_device,move |res|{
                            let _ = sender.send(Event::Added(res).into());
                        })
                    },
                    OutputEvent::DefaultChanged => {
                        self.worker.get_default_output_device(ctx, move|name| {
                            let _ = sender.send(Event::DefaultChanged(name).into());
                        })
                    },
                    OutputEvent::Changed(index_device) => {
                        self.worker.get_output_device_by_index(ctx,index_device,move |res|{
                            let _ = sender.send(Event::OutputChanged(res).into());
                        })
                    },
                }
            }, 

        }
    } 
}