//! 基于 Rust 的文件压缩工具
//! 
//! 支持使用 LZ77 算法进行文件的压缩与解压缩
//! 包含高度优化的实现，支持大文件处理和多线程并行压缩

use clap::{Parser, Subcommand};
use std::fs::File;
use num_cpus;

mod algorithms;
mod error;

use crate::algorithms::lz77_highly_optimized::{Lz77HighlyOptimizedCompressor, Lz77HighlyOptimizedDecompressor};
use crate::algorithms::folder_compression::{FolderCompressionOptions, compress_folder as compress_folder_func, decompress_folder as decompress_folder_func};
use crate::error::Result;

/// 命令行参数结构
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

/// 子命令枚举
#[derive(Subcommand, Debug)]
enum Commands {
    /// 压缩文件
    Compress {
        /// 输入文件路径
        input: String,

        /// 输出文件路径
        output: String,

        /// 压缩级别（1-9，默认为 6）
        #[arg(short, long, default_value_t = 6)]
        level: u8,

        /// 线程数（默认为 CPU 核心数）
        #[arg(short, long, default_value_t = 0)]
        threads: usize,
    },

    /// 解压缩文件
    Decompress {
        /// 输入文件路径
        input: String,

        /// 输出文件路径
        output: String,
    },

    /// 压缩文件夹
    CompressFolder {
        /// 输入文件夹路径
        input: String,

        /// 输出压缩文件路径
        output: String,

        /// 压缩级别（1-9，默认为 6）
        #[arg(short, long, default_value_t = 6)]
        level: u8,

        /// 线程数（默认为 CPU 核心数）
        #[arg(short, long, default_value_t = 0)]
        threads: usize,
    },

    /// 解压缩文件夹
    DecompressFolder {
        /// 输入压缩文件路径
        input: String,

        /// 输出文件夹路径
        output: String,
    },
}

/// 压缩文件
fn compress_file(input_path: &str, output_path: &str, level: u8, threads: usize) -> Result<()> {
    // 打开输入文件
    let input_file = File::open(input_path)?;

    // 打开输出文件
    let output_file = File::create(output_path)?;

    // 根据压缩级别调整窗口大小和查找缓冲区大小
    let (window_size, lookahead_size) = match level {
        1..=2 => (8192, 128),   // 低压缩级别，小窗口
        3..=4 => (16384, 192),  // 中低压缩级别
        5..=6 => (32768, 256),  // 中压缩级别，默认窗口
        7..=8 => (65536, 384),  // 中高压缩级别
        9 => (131072, 512),     // 高压缩级别，大窗口
        _ => (32768, 256),      // 默认窗口
    };

    // 创建压缩器并执行压缩
    let compressor = Lz77HighlyOptimizedCompressor::new(window_size, lookahead_size, threads);
    compressor.compress(input_file, output_file)?;

    println!("文件压缩成功：{} -> {}", input_path, output_path);
    Ok(())
}

/// 解压缩文件
fn decompress_file(input_path: &str, output_path: &str) -> Result<()> {
    // 打开输入文件
    let input_file = File::open(input_path)?;

    // 打开输出文件
    let output_file = File::create(output_path)?;

    // 创建解压器并执行解压缩
    let mut decompressor = Lz77HighlyOptimizedDecompressor::default();
    decompressor.decompress(input_file, output_file)?;

    println!("文件解压缩成功：{} -> {}", input_path, output_path);
    Ok(())
}

/// 压缩文件夹
fn compress_folder(input_path: &str, output_path: &str, level: u8, threads: usize) -> Result<()> {
    let options = FolderCompressionOptions {
        compression_level: level,
        num_threads: if threads > 0 { threads } else { num_cpus::get() },
        show_progress: true,
    };

    let stats = compress_folder_func(input_path, output_path, Some(options))?;

    println!("文件夹压缩成功：{} -> {}", input_path, output_path);
    println!("统计信息：");
    println!("- 处理文件数: {}", stats.files_processed);
    println!("- 处理文件夹数: {}", stats.folders_processed);
    println!("- 原始大小: {:.2} MB", stats.original_size as f64 / (1024.0 * 1024.0));
    println!("- 压缩后大小: {:.2} MB", stats.compressed_size as f64 / (1024.0 * 1024.0));
    println!("- 压缩率: {:.2}%", stats.compression_ratio);

    Ok(())
}

/// 解压缩文件夹
fn decompress_folder(input_path: &str, output_path: &str) -> Result<()> {
    let stats = decompress_folder_func(input_path, output_path)?;

    println!("文件夹解压成功：{} -> {}", input_path, output_path);
    println!("统计信息：");
    println!("- 处理文件数: {}", stats.files_processed);
    println!("- 处理文件夹数: {}", stats.folders_processed);
    println!("- 原始大小: {:.2} MB", stats.original_size as f64 / (1024.0 * 1024.0));
    println!("- 压缩后大小: {:.2} MB", stats.compressed_size as f64 / (1024.0 * 1024.0));
    println!("- 压缩率: {:.2}%", stats.compression_ratio);

    Ok(())
}

fn main() {
    // 解析命令行参数
    let cli = Cli::parse();

    // 处理命令
    let result = match &cli.command {
        Commands::Compress {
            input,
            output,
            level,
            threads,
        } => compress_file(&input, &output, *level, *threads),
        Commands::Decompress { input, output } => decompress_file(&input, &output),
        Commands::CompressFolder {
            input,
            output,
            level,
            threads,
        } => compress_folder(&input, &output, *level, *threads),
        Commands::DecompressFolder { input, output } => decompress_folder(&input, &output),
    };

    // 处理错误
    if let Err(e) = result {
        eprintln!("错误：{}", e);
        std::process::exit(1);
    }
}
