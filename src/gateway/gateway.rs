use std::collections::HashMap;
use std::fs;
use std::os::unix::net::{UnixListener, UnixStream}; 
use std::io::{BufRead, BufReader, Read, Write};         
use std::sync::mpsc::{Receiver, Sender};      
use std::thread;
use crate::RequestId;
use crate::gateway::message::GatewayRequest;
use super::message::Request;
use crate::output::{self, protocol};
use crate::business::business::{self, Reply,Response};
use crate::protocol::opcode;
use crate::protocol::encode::Encode;
const CLIENT_LIMITS: usize = 10;
const SOCKET_PATH: &str = "/tmp/simple_audio_service.sock";
use base64::{engine::general_purpose, Engine as _};
use thiserror::Error;

pub enum MailBox{
    Business(BusinessMessage),
    Client(ClientMessage),
}

pub enum BusinessMessage{
    Reply(Reply),
    Event(EventMessage)
}

pub enum EventMessage{
    OUTPUT(output::protocol::Event)
}

impl Encode for EventMessage{
    fn encode(&self,buf:&mut Vec<u8>) {
        match self {
            EventMessage::OUTPUT(event) => {
                event.encode(buf);
            }
        }
    }
}

type ClientId = usize;
type ClientRequestId = u64;
struct PendingRequest{
    client: ClientId,
    client_request_id: ClientRequestId,
}


enum ClientMessage{
    Connect(UnixStream),
    Request(ClientRequest),
    Disconnect(ClientId),
}



pub struct Gateway{
    next_request_id: RequestId,
    pending_request: HashMap<RequestId,PendingRequest>,
    clients_unix_stream:  Vec<Option<UnixStream>>,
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
        let mut clients_unix_stream = Vec::with_capacity(10);
        for _ in 0..CLIENT_LIMITS{
            clients_unix_stream.push(None);
        }
        Self {
            next_request_id: 0, 
            pending_request: HashMap::new(),
            clients_unix_stream, sender,receiver,business,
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

    fn handle_business_message(&mut self, message: BusinessMessage){

        match message{
            BusinessMessage::Event(event) => self.broadcast(event),
            BusinessMessage::Reply(reply) => self.handle_reply(reply),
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
                    for device_info in list_outputs{
                        device_info.encode(&mut self.buffer);
                    }
                },
                Response::GetDefaultIndex(index) => {
                    self.buffer.push(opcode::DEFAULT_OUTPUT);
                    self.buffer.extend_from_slice(&client_request_id_slice);
                    self.buffer.extend_from_slice(&index.to_be_bytes());
                },
            }
            println!("{:?}",self.buffer);
            let message = &self.encode_message().into_bytes();
            if let Some(Some(stream)) = self.clients_unix_stream.get_mut(client_id){
                write_message(stream,message);
            }
        }
        self.pending_request.remove(&req_id);
    }

    fn broadcast(&mut self, event: EventMessage){

        event.encode(&mut self.buffer);
        let message = &self.encode_message().into_bytes();

        for client in self.clients_unix_stream.iter_mut(){
            if let Some(stream) = client{
                write_message(stream, message);
            }
        }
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
                    println!("--> SEND");

        self.next_request_id+=1;

        // mailbox
    }
    fn handle_new_connect(&mut self,stream: UnixStream){
        let idx = match self.clients_unix_stream.iter().position(|f| f.is_none()){
            Some(id) => id,
            None =>{

                return ;
                //
                // contiue;
            }  
        };
        let mut write_half = match stream.try_clone() {
            Ok(stream) => stream,
            Err(e) => {
                return;
            }            
        };
        write_half.write_all("OK\n".as_bytes()).ok();
        self.clients_unix_stream[idx] = Some(write_half);
        self.change_connect_availble();
        spawn_client_listener(stream,idx,self.sender.clone());
    }

    fn change_connect_availble(&self){
        let mut left = 0;
        for connect in &self.clients_unix_stream{
            if connect.is_none(){
                left+=1;
            }
        }
        println!("{} ",left);
    }

    fn handle_client_disconnect(&mut self, client_id: ClientId){
        self.clients_unix_stream[client_id] = None;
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



struct ClientRequest{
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
        opcode::GET_DEFAULT_OUTPUT => {
                                println!("DA");

            Request::Output(output::protocol::Request::GetDefaultIndex)},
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
        _ => return Err(ListernerErr::WrongMessage),
    };
          println!("{:?}",buf);
        println!("{:?}",type_request == opcode::GET_OUTPUTS);
    Ok((client_request_id, request))
    
}

// fn get_index



fn spawn_client_listener(mut reading_stream: UnixStream,client_id: ClientId,sender_to_gwm: Sender<MailBox>){
    thread::spawn(move || {
        let mut buf: Vec<u8> = Vec::with_capacity(1024);
        let mut reader = BufReader::new(reading_stream);
        while let Ok(_) = listener(&mut reader, &mut buf){
            if let Ok(binary) = decode_base64(&mut buf){
                // let (client_request_id, request) = parse_request(binary).unwrap_or(break);
                // let _ = sender_to_gwm.send(ClientRequest::new(client_id, client_request_id, request).into());
                let (client_request_id, request) = match parse_request(binary) {
    Ok(res) => res,
    Err(err) => {
        println!("Parse request thất bại do lỗi: {:?}", err);
        break; // Lúc này mới break
    }
};
println!("Parse ");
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