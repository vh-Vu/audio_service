use std::collections::HashMap;
use std::fs;
use std::os::unix::net::{UnixListener, UnixStream}; 
use std::io::{Read, Write};         
use std::sync::mpsc::{self, Receiver, Sender};      
use std::thread;
use crate::RequestId;
use crate::gateway::gateway::ClientMessage::Disconnect;
use crate::gateway::message::GatewayRequest;
use super::message::Request;
use super::output;
use crate::business::business;
// use crate::AudioCommand;

const CLIENT_LIMITS: usize = 10;
const SOCKET_PATH: &str = "/tmp/audio.sock";




pub enum MailBox{
    Business(business::GatewayReply),
    Client(ClientMessage),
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
    business: Sender<business::MailBox> 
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
            clients_unix_stream, sender,receiver,business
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
                MailBox::Business(res) => self.handle_business_replay(res),
            }
        }
    
        Ok(())
    }

    fn handle_business_replay(&mut self, res: business::GatewayReply){
        let req_id = res.request_id;
        if let Some(pending_request) = self.pending_request.get(&req_id){
            let client_id = pending_request.client;
           let _client_request_id = pending_request.client_request_id;

            let text = format!("{:#?}", res.response);
        use std::io::Write;
           self.clients_unix_stream[client_id]
                .as_mut()
                .unwrap()
                .write_all(text.as_bytes())
                .unwrap();
        }

        self.pending_request.remove(&req_id);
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
                output::GET_LIST_DEVICES => Request::Output(output::Request::GetListDevices),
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
