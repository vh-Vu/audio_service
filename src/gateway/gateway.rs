use std::collections::HashMap;
use std::fs;
use std::os::unix::net::{UnixListener, UnixStream}; 
use std::io::{BufRead, BufReader, Write};         
use std::sync::mpsc::{Receiver, Sender};      
use std::thread;
use crate::{RequestId, playback_stream};
use crate::output::{self};
use crate::business::business::{self};
use crate::protocol::opcode;
use crate::protocol::encode::Encode;
const SOCKET_PATH: &str = "/tmp/simple_audio_service.sock";
use base64::{engine::general_purpose, Engine as _};
use thiserror::Error;
use crate::protocol::gw_bus::*;

#[derive(Debug)]
pub enum MailBox{
    Business(Message),
    Client(ClientMessage),
}


type ClientId = usize;
type ClientRequestId = u64;
struct PendingRequest{
    client: ClientId,
    client_request_id: ClientRequestId,
}

#[derive(Debug)]
pub enum ClientMessage{
    Connect(UnixStream),
    Request(ClientRequest),
    Disconnect(ClientId),
}



pub struct Gateway{
    next_request_id: RequestId,
    next_client_id: ClientId,
    pending_request: HashMap<RequestId,PendingRequest>,
    clients_unix_stream: HashMap<ClientId,UnixStream>,
    sender: Sender<MailBox>,
    receiver: Receiver<MailBox>,
    business: Sender<business::MailBox>,
    buffer: Vec<u8> 
}
impl From<UnixStream> for MailBox{
    fn from(stream: UnixStream) -> Self {
        MailBox::Client(ClientMessage::Connect(stream))
    }
}
impl Gateway{
    pub fn new(sender: Sender<MailBox>, receiver: Receiver<MailBox>,
        business:Sender<business::MailBox>
    ) -> Self{
        Self {
            next_request_id: 0,
            next_client_id: 0, 
            pending_request: HashMap::new(),
            clients_unix_stream: HashMap::new(), 
            sender,receiver,business,
            buffer: Vec::with_capacity(1024),
        }
    }

    pub fn run(&mut self) -> std::io::Result<()> {

        if fs::metadata(SOCKET_PATH).is_ok() {
            fs::remove_file(SOCKET_PATH)?;
        }
        let listener = UnixListener::bind(SOCKET_PATH)?;
       
        socket_listener(listener,self.sender.clone());

        while let Ok(message) = self.receiver.recv(){
            match message{
                MailBox::Client(client_message) => {
                    match client_message {
                        ClientMessage::Connect(stream) => self.handle_new_connect(stream),
                        ClientMessage::Request(client_request) => self.handle_client_request(client_request),
                        ClientMessage::Disconnect(client_id) => self.handle_client_disconnect(client_id),
                    }
                }
                MailBox::Business(message) => self.handle_business_message(message),
            }
        }
    
        Ok(())
    }

    fn handle_business_message(&mut self, message: Message){

        match message{
            Message::Event(event) => self.broadcast(event),
            Message::Reply(reply) => self.handle_reply(reply),
        }

    }

    fn handle_reply(&mut self, reply: Reply){
        let req_id = reply.request_id;
        let response = reply.response;
        if let Some(pending_request) = self.pending_request.get(&req_id){
            let client_id = pending_request.client;
            let client_request_id_slice = pending_request.client_request_id.to_be_bytes();

            match response {
                Response::OK => {
                    self.buffer.push(opcode::OK);
                    self.buffer.extend_from_slice(&client_request_id_slice);
                }
                Response::Error(err) => {
                    self.buffer.push(opcode::ERROR);
                    self.buffer.extend_from_slice(&client_request_id_slice);
                    self.buffer.extend_from_slice(&err.into_bytes());
                }
                Response::GetOutputDevicesList(list_outputs) =>{
                    self.buffer.push(opcode::LIST_OUTPUTS);
                    self.buffer.extend_from_slice(&client_request_id_slice);
                    list_outputs.into_iter().for_each(|device_info| device_info.encode(&mut self.buffer));
                },
                Response::GetDefaultIndex(index) => {
                    self.buffer.push(opcode::DEFAULT_OUTPUT);
                    self.buffer.extend_from_slice(&client_request_id_slice);
                    index.encode(&mut self.buffer);
                },
                Response::GetPlaybackList(list) => {
                    self.buffer.push(opcode::LIST_PLAYBACKS);
                    self.buffer.extend_from_slice(&client_request_id_slice);
                    list.into_iter().for_each(|playback_stream_info| playback_stream_info.encode(&mut self.buffer));
                }
            }
            let message = &self.encode_message().into_bytes();
            if let Some(stream) = self.clients_unix_stream.get_mut(&client_id){
                write_message(stream,message);
            }
        }
        self.pending_request.remove(&req_id);
    }


    fn broadcast(&mut self, event: EventMessage){

        event.encode(&mut self.buffer);
        let message = &self.encode_message().into_bytes();
        self.clients_unix_stream.values_mut().for_each(|stream|  write_message(stream, message));

    }

    fn encode_message(&mut self) -> String{
        let mut encoded = general_purpose::STANDARD.encode(&self.buffer);
        encoded.push('\n');
        self.buffer.clear();
        encoded
    }

    fn handle_client_request(&mut self, client_request: ClientRequest){
        let request = client_request.request;
        let pending_request: PendingRequest =  PendingRequest{
            client: client_request.client_id,
            client_request_id: client_request.client_request_id
        };
        self.pending_request.insert(self.next_request_id, pending_request);
        self.business.send(GatewayRequest::new(self.next_request_id, request).into()).ok();

        self.next_request_id+=1;

    }
    fn handle_new_connect(&mut self,stream: UnixStream){
        let mut write_half = match stream.try_clone() {
            Ok(stream) => stream,
            Err(_) => {
                return;
            }            
        };
        write_half.write_all("OK\n".as_bytes()).ok();
        self.clients_unix_stream.insert(self.next_client_id,write_half);
        spawn_client_listener(stream,self.next_client_id,self.sender.clone());
        self.next_client_id+=1;

    }

    fn handle_client_disconnect(&mut self, client_id: ClientId){
        self.clients_unix_stream.remove(&client_id);
    }


}


fn socket_listener(listener: UnixListener, sender_to_gwm: Sender<MailBox>){
    thread::spawn(move|| {
        while let Ok((stream, _)) = listener.accept() {
            let _ = sender_to_gwm.send(stream.into());
        }
    });
}


#[derive(Debug)]
pub struct ClientRequest{
    pub client_id: ClientId,
    pub client_request_id: ClientRequestId,
    pub request: Request,
}
impl ClientRequest {
    pub fn new(client_id: ClientId, client_request_id: ClientRequestId,request: Request) -> Self{
        Self { client_id, client_request_id, request }
    }
}

impl From<ClientRequest> for MailBox{
    fn from(client_request: ClientRequest) -> Self {
        MailBox::Client(ClientMessage::Request(client_request))
    }
}


fn parse_request(buf: Vec<u8>) -> Result<(ClientRequestId,Request),ListernerErr>{
    let len = buf.len();
    if len < 9 {return Err(ListernerErr::WrongMessage)}
    fn read_u64(buf: &[u8], start: usize) -> Result<u64, ListernerErr> {
        let slice = buf.get(start..start+8).ok_or(ListernerErr::WrongMessage)?;
        let mut arr = [0u8; 8];
        arr.copy_from_slice(slice);
        Ok(u64::from_be_bytes(arr))
    }
    fn read_u32(buf: &[u8], start: usize) -> Result<u32, ListernerErr> {
        let slice = buf.get(start..start+4).ok_or(ListernerErr::WrongMessage)?;
        let mut arr = [0u8; 4];
        arr.copy_from_slice(slice);
        Ok(u32::from_be_bytes(arr))
    }
    fn read_f32(buf: &[u8], start: usize) -> Result<f32, ListernerErr> {
        let slice = buf.get(start..start+4).ok_or(ListernerErr::WrongMessage)?;
        let mut arr = [0u8; 4];
        arr.copy_from_slice(slice);
        Ok(f32::from_be_bytes(arr))
    }
    let type_request = buf[0];
    let client_request_id = read_u64(&buf,1)?;
    

    let request = match type_request {
        opcode::GET_OUTPUTS => Request::Output(output::protocol::Request::GetListDevices),
        opcode::GET_DEFAULT_OUTPUT => Request::Output(output::protocol::Request::GetDefaultIndex),
        opcode::SET_OUTPUT_MUTE => {
            let index = read_u32(&buf, 9)?;
            Request::Output(output::protocol::Request::SetMute(index))
        }
        opcode::SET_OUTPUT_UNMUTE => {
            if len < 13 {return Err(ListernerErr::WrongMessage)}
            let index = read_u32(&buf, 9)?;

            Request::Output(output::protocol::Request::SetUnMute(index))
        }
        opcode::SET_DEFAULT_OUTPUT => {
            if len < 13 {return Err(ListernerErr::WrongMessage)}
            let index = read_u32(&buf, 9)?;

            Request::Output(output::protocol::Request::SetDefault(index))
        }
        opcode::SET_OUTPUT_VOLUME => {
            if len < 17 {return Err(ListernerErr::WrongMessage)}
            let index = read_u32(&buf, 9)?;
            let vol = read_f32(&buf, 13)?;
            Request::Output(output::protocol::Request::SetVolume(index,vol))
        },
        opcode::GET_PLAYBACKS => Request::Playback(playback_stream::protocol::Request::GetPlaybacks),
        opcode::SET_PLAYBACK_VOLUME => {
            if len < 17 {return Err(ListernerErr::WrongMessage)}

            let index = read_u32(&buf, 9)?;
            let vol = read_f32(&buf, 13)?;
            Request::Playback(playback_stream::protocol::Request::SetVolume(index,vol))
        },
        opcode::SET_PLAYBACK_MUTE => {
            if len < 13 {return Err(ListernerErr::WrongMessage)}
            let index = read_u32(&buf, 9)?;
            Request::Playback(playback_stream::protocol::Request::SetMute(index))
        }
        opcode::SET_PLAYBACK_UNMUTE => {
            if len < 13 {return Err(ListernerErr::WrongMessage)}
            let index = read_u32(&buf, 9)?;
            Request::Playback(playback_stream::protocol::Request::SetUnMute(index))
        }
        opcode::MOVE_PLAYBACK => {
            if len < 17 {return Err(ListernerErr::WrongMessage)}

            let index = read_u32(&buf, 9)?;
            let index_device = read_u32(&buf, 13)?;
            Request::Playback(playback_stream::protocol::Request::MovePlayback(index, index_device))
        },
        opcode::SUBSCRIBE_VU => {
            Request::RecordStream(true)
        }
        opcode::UNSUBSCRIBE_VU => {
            Request::RecordStream(false)
        }
        _ => return Err(ListernerErr::WrongMessage),
    };

    Ok((client_request_id, request))
    
}



#[cfg(test)]
mod tests {
    use crate::protocol::opcode;
    use super::*;
    const DUMMY_INDEX: u32 = 10101010;
    const DUMMY_REQUEST: [u8;8] = [0;8];
    const DUMMY_VOL: f32 = 0.01;
    #[test]
    fn test_parse_request_1() {
        let mut buf = Vec::new();
        buf.push(opcode::GET_OUTPUTS);
        buf.extend_from_slice(&DUMMY_REQUEST);
        let (red_id,res) = super::parse_request(buf).expect("Should parse seccessfully");
        assert_eq!(red_id,0);
        assert_eq!(res,Request::Output(output::protocol::Request::GetListDevices));
    }

    #[test]
    fn test_parse_request_2() {
        let mut buf = Vec::new();
        buf.push(opcode::SET_DEFAULT_OUTPUT);
        buf.extend_from_slice(&DUMMY_REQUEST);
        buf.extend_from_slice(&DUMMY_INDEX.to_be_bytes());

        let (red_id,res) = super::parse_request(buf).expect("Should parse seccessfully");
        assert_eq!(red_id,0);
        assert!(matches!(res,Request::Output(output::protocol::Request::SetDefault(_))));

        match res {
            Request::Output(output::protocol::Request::SetDefault(i)) => {
                assert_eq!(i, DUMMY_INDEX);
            }
            other => panic!("unexpected request variant: {:?}", other),
        }
    }

    #[test]
    fn test_parse_request_3() {
        let mut buf = Vec::new();
        buf.push(opcode::SET_OUTPUT_VOLUME);
        buf.extend_from_slice(&DUMMY_REQUEST);
        buf.extend_from_slice(&DUMMY_INDEX.to_be_bytes());
        buf.extend_from_slice(&(DUMMY_VOL).to_be_bytes());
        let (red_id,res) = super::parse_request(buf).expect("Should parse seccessfully");
        assert_eq!(red_id,0);
        assert!(matches!(res,Request::Output(output::protocol::Request::SetVolume(_,_))));

        match res {
            Request::Output(output::protocol::Request::SetVolume(index,vol)) => {
                assert_eq!(index, DUMMY_INDEX);
                assert_eq!(vol, DUMMY_VOL);
            }
            other => panic!("unexpected request variant: {:?}", other),
        }
    }

    #[test]
    fn test_parse_request_4() {
        let mut buf = Vec::new();
        buf.push(opcode::MOVE_PLAYBACK);
        let mut d: [u8;8] = [0;8];
        d[7] = 12;
        buf.extend_from_slice(&d);
        buf.extend_from_slice(&DUMMY_INDEX.to_be_bytes());
        buf.extend_from_slice(&(113_u32).to_be_bytes());
        let (red_id,res) = super::parse_request(buf).expect("Should parse seccessfully");
        assert_eq!(red_id,12);
        assert!(matches!(res,Request::Playback(playback_stream::protocol::Request::MovePlayback(_, _))));

        match res {
            Request::Playback(playback_stream::protocol::Request::MovePlayback(index, index_device)) => {
                assert_eq!(index,DUMMY_INDEX);
                assert_eq!(index_device,113_u32);
            }
            other => panic!("unexpected request variant: {:?}", other),
        }
    }
    
    #[test]
    fn test_parse_request_not_enought_len() {
        let mut buf = Vec::new();
        buf.push(opcode::GET_OUTPUTS);
        buf.extend_from_slice(&DUMMY_REQUEST);
        buf.pop();
        let res = super::parse_request(buf);
        assert!(matches!(res,Err(ListernerErr::WrongMessage)));
    }

    #[test]
    fn test_parse_request_wrong_code() {
        let mut buf = Vec::new();
        buf.push(255);
        buf.extend_from_slice(&DUMMY_REQUEST);
        let res = super::parse_request(buf);
        assert!(matches!(res,Err(ListernerErr::WrongMessage)));
    }
    use std::os::unix::net::UnixStream;
    use std::io::Write;
    use std::sync::mpsc::channel;
    use std::time::Duration;
    use base64::{engine::general_purpose};
    #[test]
    fn spawn_client_listener_receives_request_and_disconnect() {
        let (reader_stream, mut writer_stream) = UnixStream::pair().expect("pair");

        let (tx, rx) = channel::<MailBox>();

        let client_id: ClientId = 7;

        spawn_client_listener(reader_stream, client_id, tx);

        let client_request_id: u64 = 42;
        let index: u32 = 3;
        let mut bin: Vec<u8> = Vec::new();
        bin.push(opcode::SET_DEFAULT_OUTPUT);            
        bin.extend_from_slice(&client_request_id.to_be_bytes());
        bin.extend_from_slice(&index.to_be_bytes());

        let encoded = general_purpose::STANDARD.encode(&bin);
        writer_stream.write_all(encoded.as_bytes()).expect("write");
        writer_stream.write_all(b"\n").expect("write newline");
        writer_stream.flush().expect("flush");

        let received = rx.recv_timeout(Duration::from_secs(1)).expect("should get a MailBox");
        match received {
            MailBox::Client(ClientMessage::Request(client_req)) => {
                assert_eq!(client_req.client_id, client_id);
                assert_eq!(client_req.client_request_id, client_request_id);
            }
            other => panic!("expected Client Request, got {:?}", other),
        }

        drop(writer_stream);

        let after = rx.recv_timeout(Duration::from_secs(1)).expect("should get disconnect");
        match after {
            MailBox::Client(ClientMessage::Disconnect(did)) => {
                assert_eq!(did, client_id);
            }
            other => panic!("expected Disconnect, got {:?}", other),
        }
    }
}


fn spawn_client_listener(reading_stream: UnixStream,client_id: ClientId,sender_to_gwm: Sender<MailBox>){
    thread::spawn(move || {
        let mut buf: Vec<u8> = Vec::with_capacity(1024);
        let mut reader = BufReader::new(reading_stream);
        
        while let Ok(_) = listener(&mut reader, &mut buf){
            if let Ok(binary) = decode_base64(&mut buf){

                let (client_request_id, request) = match parse_request(binary) {
                    Ok(res) => res,
                    Err(_) => { break; }
                };

                let _ = sender_to_gwm.send(ClientRequest::new(client_id, client_request_id, request).into());
                buf.clear();
            }else { break }
        }


        sender_to_gwm.send(MailBox::Client(ClientMessage::Disconnect(client_id))).ok();
    });
}

fn listener(reader: &mut BufReader<UnixStream>, buf: &mut Vec<u8>) -> Result<(),ListernerErr>{
    let n= reader.read_until(b'\n', buf)?;
    if n == 0 {return Err(ListernerErr::ClientDisconnect)}
    let last = buf.pop().ok_or(ListernerErr::ClientDisconnect)?;
    if last == b'\n' {Ok(())} else {Err(ListernerErr::ClientDisconnect)}
}


#[derive(Debug,Error)]
enum ListernerErr{
    #[error("Client disconnected")]
    ClientDisconnect,

    #[error("IO Error")]
    IOErr(#[from] std::io::Error),

    #[error("Decode Error")]
    DecodeError(#[from] base64::DecodeError),
    #[error("Message not valid")]
    WrongMessage
}



fn decode_base64(buf: &mut Vec<u8>) -> Result<Vec<u8>,ListernerErr>{
    Ok(general_purpose::STANDARD.decode(buf)?)
}

fn write_message(stream: &mut UnixStream, message: &[u8]){
    stream.write_all(message).ok();
    stream.flush().ok();
}
