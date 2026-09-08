mod gateway;
mod business;
mod output;
mod protocol;
mod playback_stream;
mod client;
mod audio_backend;
use std::thread;
use std::sync::mpsc::channel;
use crate::audio_backend::audio_backend::audio_backend::AudioBackend;
use crate::gateway::gateway::*;
use crate::business::business::*;
use nix::unistd::{pipe}; 

pub type RequestId = u64;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (tx_gw,rx_gw) = channel::<gateway::gateway::MailBox>();
    let (tx_bus,rx_bus) = channel::<business::business::MailBox>();
    let tx_bus_clone = tx_bus.clone();
    let tx_gw_clone = tx_gw.clone();
    thread::spawn(move|| {
        let mut gateway = Gateway::new(tx_gw_clone,rx_gw,tx_bus_clone);
        let _ = gateway.run();
    });
    let ( read_pipe,write_pipe) = pipe().expect("nix pipe should be init");
    
    let tx_bus_clone = tx_bus.clone();

    let (tx_be,rx_be) = channel::<audio_backend::audio_backend::MailBox>();
    let tx_audio_be = tx_be.clone();
    thread::spawn(move || {
        AudioBackend::run(tx_bus_clone, tx_be, rx_be,write_pipe, read_pipe);
    });
    let mut business = Business::new(rx_bus, tx_gw, tx_audio_be, write_pipe);
    business.run();
    Ok(())
}



#[cfg(test)]
mod tests {
    use crate::business::*;
    use crate::gateway::*;
    use crate::audio_backend::*;
    use crate::output::output::Device;
    use crate::output::runtime::Request;
    use crate::protocol::bus_abe;
    use crate::protocol::bus_abe::Reply;
    use crate::protocol::gw_bus;
    use crate::protocol::gw_bus::GatewayRequest;
    use crate::protocol::gw_bus::Message;
    use std::sync::mpsc::channel;
    use std::thread;
    use libpulse_binding::volume::ChannelVolumes;
    use libpulse_binding::volume::Volume;
    use nix::unistd::{pipe};    
    use std::time::Duration;

    #[test]
    fn test_message_and_flow(){
        let (tx_gw,rx_gw) = channel::<gateway::MailBox>();
        let (tx_bus,rx_bus) = channel::<business::MailBox>();
        let (tx_be,rx_be) = channel::<audio_backend::MailBox>();
        let ( _,write_pipe) = pipe().expect("nix pipe should be init");
        let mut bus = business::Business::new(rx_bus,tx_gw,tx_be,write_pipe);
        thread::spawn(move|| {
            bus.run();
        });
        
        let request = gw_bus::Request::Output(crate::output::protocol::Request::SetDefault(14));
        let gwr = GatewayRequest::new(1114, request);
        let _ = tx_bus.send(business::MailBox::Request(gwr));

        let received = rx_gw.recv_timeout(Duration::from_secs(1)).expect("should get a MailBox");
        match received {
            gateway::MailBox::Business(Message::Reply(reply)) => {
                assert_eq!(reply.request_id,1114);
                assert!(matches!(reply.response,gw_bus::Response::Error(_))); 
            }
            other => panic!("expected Client Request, got {:?}", other),
        }
        let mut list_outputs = Vec::new();
        let device_1 = Device{
            name: "codie_1".to_string(),
            index: 152,
            alias: "ALO".to_string(),
            mute: true,
            volume: ChannelVolumes::default(),
            base: Volume::default(),
        };
        let device_2 = Device{
            name: "codie_2".to_string(),
            index: 153,
            alias: "ALO Ha".to_string(),
            mute: true,
            volume: ChannelVolumes::default(),
            base: Volume::default(),
        };
        list_outputs.push(device_1);
        list_outputs.push(device_2);
        
        let _ = tx_bus.send(business::MailBox::InitResponse(bus_abe::InitResponse::ListOutputDevices(list_outputs)));
        let _ = tx_bus.send(business::MailBox::InitResponse(bus_abe::InitResponse::DefaultOutputName("codie_2".to_string())));

        let request = gw_bus::Request::Output(crate::output::protocol::Request::GetDefaultIndex);
        let gwr = GatewayRequest::new(1116, request);
        let _ = tx_bus.send(business::MailBox::Request(gwr));
        let received = rx_gw.recv_timeout(Duration::from_secs(1)).expect("should get a MailBox");
        match received {
            gateway::MailBox::Business(Message::Reply(reply)) => {
                assert_eq!(reply.request_id,1116);
                match reply.response{
                    gw_bus::Response::GetDefaultIndex(index) => {
                        assert_eq!(153,index);
                    },
                    other => panic!("expected Client Request, got {:?}", other),

                }
            }
            other => panic!("expected Client Request, got {:?}", other),
        }


        let request = gw_bus::Request::Output(crate::output::protocol::Request::SetDefault(153));
        let gwr = GatewayRequest::new(1115, request);
        let _ = tx_bus.send(business::MailBox::Request(gwr));

        let received = rx_gw.recv_timeout(Duration::from_secs(1)).expect("should get a MailBox");
        match received {
            gateway::MailBox::Business(Message::Reply(reply)) => {
                assert_eq!(reply.request_id,1115);
                assert!(matches!(reply.response,gw_bus::Response::OK)); 
            }
            other => panic!("expected Client Request, got {:?}", other),
        }

        let request = gw_bus::Request::Output(crate::output::protocol::Request::SetDefault(152));
        let gwr = GatewayRequest::new(1155, request);
        let _ = tx_bus.send(business::MailBox::Request(gwr));


        thread::spawn(move || {
            while let Ok(be_reci) = rx_be.try_recv() { 
                match be_reci{
                    
                    audio_backend::MailBox::Business(bs_req) => {

                        let req_id = bs_req.request_id;
                        let req = bs_req.request;
                        match req{
                            bus_abe::Request::Output(Request::SetDefault(name)) => {

                                assert_eq!(&name,"codie_1");
                                let _ = tx_bus.send(business::MailBox::Reply(Reply::new(req_id, true)));
                            },
                            _ => {},
                        }
                    },
                    output => { panic!("NOT OK {:?}",output)},
                }
            };
        });
        
        let received = rx_gw.recv_timeout(Duration::from_secs(1)).expect("should get a MailBox");
        match received {
            gateway::MailBox::Business(Message::Reply(reply)) => {
                assert_eq!(reply.request_id,1155);
                assert!(matches!(reply.response,gw_bus::Response::OK)); 
            }
            other => panic!("expected Client Request, got {:?}", other),
        }
    }



}