#[allow(dead_code)]
pub trait Decode {
    fn decode(buf: &[u8], offset: usize) -> Self;
}


