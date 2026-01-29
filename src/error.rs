//! 错误处理模块
//!
//! 使用 thiserror crate 定义自定义错误类型，提供更清晰、更具体的错误信息。

use std::io;
use thiserror::Error;

/// 压缩/解压缩操作中的错误类型
#[allow(dead_code)]
#[derive(Error, Debug)]
pub enum CompressionError {
    /// I/O 错误
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    /// 压缩算法错误
    #[error("Compression algorithm error: {0}")]
    Algorithm(String),

    /// 无效的压缩数据
    #[error("Invalid compressed data: {0}")]
    InvalidData(String),

    /// 不支持的压缩算法
    #[error("Unsupported compression algorithm: {0}")]
    UnsupportedAlgorithm(String),

    /// 命令行参数错误
    #[error("Command line argument error: {0}")]
    CliError(String),
}

/// 压缩/解压缩操作的结果类型
pub type Result<T> = std::result::Result<T, CompressionError>;
