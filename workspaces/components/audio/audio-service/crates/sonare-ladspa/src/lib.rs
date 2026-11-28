pub mod abi;
pub mod assembly;
pub mod descriptor;
pub mod port;
pub mod ports;
pub mod processor;

pub use descriptor::Descriptor;
pub use port::{DefaultValue, Kind, Port};
pub use ports::Ports;
pub use processor::Processor;

mod declare_plugin;
