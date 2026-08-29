use crate::{audio_backend::audio_backend::audio_backend::AudioBackend, protocol::bus_worker::{BusinessRequest, Request}};
use crate::RequestId;
use crate::output;
use crate::playback_stream;

impl AudioBackend{

    pub fn handle_request(&mut self, req: BusinessRequest){
        let request = req.request;
        match request {
            Request::Output(output_req) => self.handle_output_request(req.request_id,output_req),
            Request::Playback(playback_req) => self.handle_playback_request(req.request_id,playback_req),
        }
    }

    fn handle_output_request(&mut self, req_id: RequestId, req: output::runtime::Request){
        type Request = output::runtime::Request;
        type Reply = crate::protocol::bus_worker::Reply;

        let sender = self.business.clone();
        let ctx = self.context.clone();

        match req{
            Request::SetDefault(name) => {
                self.worker.set_default_output_device(ctx, name.as_str(), move|res|{
                    let _ = sender.send(Reply::new(req_id,res).into());
                })
            }
            Request::SetMute(index_device) => {
                self.worker.set_mute_output_device(ctx,index_device,true,move |res| {
                    let _ = sender.send(Reply::new(req_id,res).into());
                })
            }
            Request::SetUnmute(index_device) => {
                self.worker.set_mute_output_device(ctx,index_device,false,move |res| {
                    let _ = sender.send(Reply::new(req_id,res).into());
                })
            }
            Request::SetVolume(index_device,channel_volumnes) => {
                self.worker.set_volume_output_device(ctx, index_device,&channel_volumnes,move |res| {
                    let _ = sender.send(Reply::new(req_id,res).into());
                })
            }
        }
    }


    fn handle_playback_request(&mut self, req_id: RequestId, req: playback_stream::runtime::Request){
        let sender = self.business.clone();
        let ctx = self.context.clone();
        type Request = playback_stream::runtime::Request;
        type Reply = crate::protocol::bus_worker::Reply;
        match req {
            Request::MovePlayback(index_playback,index_device) => self.worker.move_playback(ctx, index_playback, index_device, move |res| {
                    let _ = sender.send(Reply::new(req_id,res).into());
            }),
            Request::SetMute(index_playback) =>  self.worker.set_mute_playback(ctx, index_playback, true,move |res| {
                    let _ = sender.send(Reply::new(req_id,res).into());
            }),
            Request::SetUnMute(index_playback) => self.worker.set_mute_playback(ctx, index_playback, false,move |res| {
                    let _ = sender.send(Reply::new(req_id,res).into());
            }),
            Request::SetVolume(index_playback, channels_volume) => self.worker.set_volume_playback(ctx, index_playback, &channels_volume, move |res| {
                    let _ = sender.send(Reply::new(req_id,res).into());
            }),
        }
    }


}