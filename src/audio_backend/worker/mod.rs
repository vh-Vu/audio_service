
use libpulse_binding::operation::Operation;
use libpulse_binding::operation::State;
use libpulse_binding::context::introspect::{ClientInfo, ServerInfo, SinkInfo, SinkInputInfo};
use libpulse_binding::callbacks::ListResult;
mod sink;
mod sink_input;
mod client;
pub struct Worker{
    keep_operations_callback_alive: Vec<KeepOperationAlive>,
}

impl Worker{
    pub fn new() -> Self{
        Self { keep_operations_callback_alive: Vec::new()}
    }

    pub fn retain_callback(&mut self){
        self.keep_operations_callback_alive.retain(|op| {
            op.is_running()
        });
    }
}




enum KeepOperationAlive{
    SinkOperation(Operation< dyn FnMut(ListResult<&SinkInfo<'_>>) + 'static>),
    ServerOperation(Operation<dyn FnMut(&ServerInfo<'_>) + 'static>),
    RequestOperation(Operation<dyn FnMut(bool) + 'static> ),
    AppOperation(Operation<dyn FnMut(ListResult<&SinkInputInfo<'_>>) + 'static>),
    ClientOperation(Operation<dyn FnMut(ListResult<&ClientInfo<'_>>) + 'static>),
}

trait IsRunning {
    fn is_running(&self) -> bool;
}

impl IsRunning for KeepOperationAlive{
    fn is_running(&self) -> bool {
        match self {
            KeepOperationAlive::RequestOperation(op) => op.get_state() == State::Running,
            KeepOperationAlive::ServerOperation(op) => op.get_state() == State::Running,
            KeepOperationAlive::SinkOperation(op) => op.get_state() == State::Running,
            KeepOperationAlive::AppOperation(op) => op.get_state() == State::Running,
            KeepOperationAlive::ClientOperation(op) => op.get_state() == State::Running,
        }
    }
}