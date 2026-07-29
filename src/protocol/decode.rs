use crate::output::protocol::Event;


pub trait Decode {
    fn decode(buf: &[u8], offset: usize) -> Self;
}


