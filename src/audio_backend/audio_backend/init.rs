
use super::audio_backend::AudioBackend;
use crate::protocol::bus_worker::{InitRequest,InitResponse};

impl AudioBackend{

    pub fn handle_init_request(&mut self, init_request: InitRequest){
        let sender = self.business.clone();
        match init_request {
            InitRequest::GetDefaultOutputDevice => {
                self.worker.get_default_output_device(self.context.clone(),
                move|name| { 
                    let _ = sender.send(InitResponse::DefaultOutputName(name).into());
                })
            },
            InitRequest::GetOutputDevicesList => {
                self.worker.get_list_output_device(self.context.clone(), move|list|
                {
                    let _ = sender.send(InitResponse::ListOutputDevices(list).into());
                });
            },
            InitRequest::GetPlaybackStreamList => {
                let callback = move|message|{
                    let _ = sender.send(InitResponse::ListPlaybackStream(message).into());
                };
                self.worker.get_playback_streams_list(self.context.clone(),callback,);
            }
            InitRequest::GetClientsUsingOutputList => {
                self.worker.get_clients_list(self.context.clone(),move |clients| {
                    let _ = sender.send(InitResponse::ListClientUsingOutput(clients).into());
                })
            },
        }
    }
}