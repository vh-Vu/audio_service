
use crate::{audio_backend::audio_backend::audio_backend::AudioBackend, protocol::bus_worker::MonitorRequest};



impl AudioBackend{
    pub fn handle_monitor_request(&mut self, req: MonitorRequest){
        let context = self.context.clone();
        let sender = self.business.clone();
        match req {
            MonitorRequest::SubscribePlaybacks(list) => self.stream_record.subscribe_playbacks(context, list, sender), 
            MonitorRequest::UnSubscribeStreams=> self.stream_record.unsubscribe_all_streams(),
            MonitorRequest::SubscribeOutputs(list) => self.stream_record.subscribe_outputs(list,context,sender),
            MonitorRequest::UnSubscribeStream(index_stream) => self.stream_record.unsubscribe_a_stream(index_stream),
            MonitorRequest::SubscribeOutput((index_device,name)) => self.stream_record.subscribe_an_output(context, index_device, name.as_str(),sender),
            MonitorRequest::SubscribePlayback(index_playback) => self.stream_record.subscribe_a_playback(context, index_playback,sender),
        }
    }
}
