use std::collections::HashMap;
use std::fs;
use std::os::unix::net::{UnixListener, UnixStream}; 
use std::io::{Read, Write};         
use std::process::Output;
use std::sync::mpsc::{self, Receiver, Sender};      
use std::thread;
use crate::RequestId;
use crate::gateway::message::GatewayRequest;
use super::message::Request;
use crate::output::{self, protocol};
use crate::business::business::{self, Reply,Response};
use crate::output::protocol::*;
use crate::protocol::opcode;
use crate::protocol::encode::Encode;
const CLIENT_LIMITS: usize = 10;
const SOCKET_PATH: &str = "/tmp/simple_audio_service.sock";
// use std::io::Write;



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
        // self.0(buf);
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
                }
            }
            self.clients_unix_stream[client_id]
            .as_mut().unwrap()
            .write_all(&self.buffer).unwrap();
            self.buffer.clear();
        }
        self.pending_request.remove(&req_id);
    }

    fn broadcast(&mut self, event: EventMessage){


        event.encode(&mut self.buffer);
        for client in self.clients_unix_stream.iter_mut(){
            if let Some(stream) = client{
                stream.write_all(&self.buffer).unwrap();
            }
        }
        self.buffer.clear();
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
        let write_half = match stream.try_clone() {
            Ok(stream) => stream,
            Err(e) => {
                return;
            }            
        };
        self.clients_unix_stream[idx] = Some(write_half);
        spawn_client_listener(stream,idx,self.sender.clone());
    }

    fn handle_client_disconnect(&mut self, client_id: ClientId){
        self.clients_unix_stream[client_id] = None;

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


fn parse_request(reading_stream: &mut UnixStream, buf: &mut[u8;1024]) -> Option<(ClientRequestId,Request)>{
    match reading_stream.read_exact(&mut buf[..9]) {
        Ok(()) => {
            let type_request = buf[0];
            let client_request_id = u64::from_be_bytes(buf[1..9].try_into().unwrap());
            let request = match type_request {
                GET_OUTPUTS => Request::Output(output::protocol::Request::GetListDevices),
                _ => {
                    return None
                },
            };
            Some((client_request_id, request))
        }
        Err(e) => None,
    }
}



fn spawn_client_listener(mut reading_stream: UnixStream,client_id: ClientId,sender_to_gwm: Sender<MailBox>){
    thread::spawn(move || {
        let mut buf: [u8; 1024] = [0; 1024];
        while let Some((client_request_id,request)) = parse_request(&mut reading_stream, &mut buf){
            sender_to_gwm.send(ClientRequest::new(client_id, client_request_id, request).into());
        }
        sender_to_gwm.send(MailBox::Client(ClientMessage::Disconnect(client_id))).ok();
    });
}
