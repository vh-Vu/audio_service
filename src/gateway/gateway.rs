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
        self.change_connect_availble();
        spawn_client_listener(stream,self.next_client_id,self.sender.clone());
        self.next_client_id+=1;

    }

    fn change_connect_availble(&self){
       
    }

    fn handle_client_disconnect(&mut self, client_id: ClientId){
        self.clients_unix_stream.remove(&client_id);
        println!("Some one out");
    }


}


fn socket_listener(listener: UnixListener, sender_to_gwm: Sender<MailBox>){
    thread::spawn(move|| {
        let mut count = 0;
        while let Ok((stream, _)) = listener.accept() {
            println!("--> Kết nối thứ: {}",count);
            sender_to_gwm.send(stream.into()).ok();
            count+=1;
        }
    });
}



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
    if buf.len() < 9 {return Err(ListernerErr::WrongMessage)}
    let type_request = buf[0];
    let client_request_id = u64::from_be_bytes(buf[1..9].try_into().unwrap());
  

    let request = match type_request {
        opcode::GET_OUTPUTS => Request::Output(output::protocol::Request::GetListDevices),
        opcode::GET_DEFAULT_OUTPUT => Request::Output(output::protocol::Request::GetDefaultIndex),
        opcode::SET_OUTPUT_MUTE => {
            let index = u32::from_be_bytes(buf[9..13].try_into().unwrap());
            Request::Output(output::protocol::Request::SetMute(index))
        }
        opcode::SET_OUTPUT_UNMUTE => {
            let index = u32::from_be_bytes(buf[9..13].try_into().unwrap());
            Request::Output(output::protocol::Request::SetUnMute(index))
        }
        opcode::SET_DEFAULT_OUTPUT => {
            let index = u32::from_be_bytes(buf[9..13].try_into().unwrap());
            Request::Output(output::protocol::Request::SetDefault(index))
        }
        opcode::SET_OUTPUT_VOLUME => {
            let index = u32::from_be_bytes(buf[9..13].try_into().unwrap());
            let vol = f32::from_be_bytes(buf[13..17].try_into().unwrap());
            Request::Output(output::protocol::Request::SetVolume(index,vol))
        },
        opcode::GET_PLAYBACKS => Request::Playback(playback_stream::protocol::Request::GetPlaybacks),
        opcode::SET_PLAYBACK_VOLUME => {
            let index = u32::from_be_bytes(buf[9..13].try_into().unwrap());
            let vol = f32::from_be_bytes(buf[13..17].try_into().unwrap());
            Request::Playback(playback_stream::protocol::Request::SetVolume(index,vol))
        },
        opcode::SET_PLAYBACK_MUTE => {
            let index = u32::from_be_bytes(buf[9..13].try_into().unwrap());
            Request::Playback(playback_stream::protocol::Request::SetMute(index))
        }
        opcode::SET_PLAYBACK_UNMUTE => {
            let index = u32::from_be_bytes(buf[9..13].try_into().unwrap());
            Request::Playback(playback_stream::protocol::Request::SetUnMute(index))
        }
        opcode::MOVE_PLAYBACK => {
            let index = u32::from_be_bytes(buf[9..13].try_into().unwrap());
            let index_device = u32::from_be_bytes(buf[13..17].try_into().unwrap());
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
