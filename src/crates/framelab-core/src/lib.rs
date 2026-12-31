//! Lõi FrameLab: đọc file project, tách khung, mã hoá bản tin, chạy máy trạng thái.
//! Không gọi I/O và không tự đọc đồng hồ; bên gọi truyền dữ liệu và thời gian vào.

pub mod codec;
pub mod command;
pub mod config;
pub mod engine;
pub mod fault;
pub mod frame;
pub mod lang;
pub mod modbus;
pub mod model;
pub mod preview;
pub mod value;

pub use engine::{ConnId, Engine, Input, LogEvent, Output};
pub use fault::Fault;
pub use model::{Device, Project, load};
pub use value::{Value, one_line};
