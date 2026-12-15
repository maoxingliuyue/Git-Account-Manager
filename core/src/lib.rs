//! # gam-core
//!
//! 本 crate 是产品的**唯一真相源**：身份解析、配置生成、安全写盘、仓库体检、SSH 与钥匙串管理。
//! 不依赖 Tauri，因此可以脱离 GUI 做单元测试与真实 git 对照测试。

pub mod apply;
pub mod credential;
pub mod model;
pub mod platform;
pub mod renderer;
pub mod resolver;
pub mod scan;
pub mod ssh;
pub mod store;

pub use apply::Applier;
pub use model::*;
pub use renderer::Renderer;
pub use resolver::Resolver;
