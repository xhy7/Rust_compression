//! 性能测试脚本
//! 
//! 用于测试不同压缩算法实现的性能对比
//! 包括压缩速度、压缩率和内存使用等指标

use criterion::{criterion_group, criterion_main, Criterion};
use std::fs::File;
use std::io::{Read, Write};
use std::time::Duration;

mod algorithms;

use algorithms::lz77::{Lz77Compressor, Lz77Decompressor};
use algorithms::lz77_optimized::{Lz77OptimizedCompressor, Lz77OptimizedDecompressor};
use algorithms::lz77_highly_optimized::{Lz77HighlyOptimizedCompressor, Lz77HighlyOptimizedDecompressor};

/// 生成测试数据
fn generate_test_data(size: usize) -> Vec<u8> {
    let mut data = Vec::with_capacity(size);
    for i in 0..size {
        // 生成一些重复模式，以便测试压缩率
        data.push((i % 256) as u8);
        // 添加一些重复序列
        if i % 100 == 0 {
            // 添加一个重复的序列
            for j in 0..20 {
                data.push(65 + (j % 26) as u8); // A-Z
            }
        }
    }
    data
}

/// 测试不同压缩器的性能
fn compression_performance(c: &mut Criterion) {
    // 生成不同大小的测试数据
    let test_sizes = vec![
        (1024 * 1024, "1MB"),      // 1MB
        (10 * 1024 * 1024, "10MB"), // 10MB
    ];

    for (size, label) in test_sizes {
        let data = generate_test_data(size);
        
        let mut group = c.benchmark_group(format!("Compression - {}", label));
        group.measurement_time(Duration::from_secs(10));
        group.sample_size(10);

        // 测试原始 LZ77 实现
        group.bench_function("Original LZ77", |b| {
            b.iter(|| {
                let compressor = Lz77Compressor::default();
                let mut output = Vec::new();
                compressor.compress(&data[..], &mut output).unwrap();
                output
            });
        });

        // 测试优化的 LZ77 实现
        group.bench_function("Optimized LZ77", |b| {
            b.iter(|| {
                let compressor = Lz77OptimizedCompressor::default();
                let mut output = Vec::new();
                compressor.compress(&data[..], &mut output).unwrap();
                output
            });
        });

        // 测试高度优化的 LZ77 实现
        group.bench_function("Highly Optimized LZ77", |b| {
            b.iter(|| {
                let compressor = Lz77HighlyOptimizedCompressor::default();
                let mut output = Vec::new();
                compressor.compress(&data[..], &mut output).unwrap();
                output
            });
        });

        group.finish();

        // 测试解压缩性能
        let mut decompression_group = c.benchmark_group(format!("Decompression - {}", label));
        decompression_group.measurement_time(Duration::from_secs(10));
        decompression_group.sample_size(10);

        // 预压缩数据
        let mut original_compressed = Vec::new();
        let mut optimized_compressed = Vec::new();
        let mut highly_optimized_compressed = Vec::new();

        let original_compressor = Lz77Compressor::default();
        original_compressor.compress(&data[..], &mut original_compressed).unwrap();

        let optimized_compressor = Lz77OptimizedCompressor::default();
        optimized_compressor.compress(&data[..], &mut optimized_compressed).unwrap();

        let highly_optimized_compressor = Lz77HighlyOptimizedCompressor::default();
        highly_optimized_compressor.compress(&data[..], &mut highly_optimized_compressed).unwrap();

        // 测试原始 LZ77 解压缩
        decompression_group.bench_function("Original LZ77", |b| {
            b.iter(|| {
                let decompressor = Lz77Decompressor::default();
                let mut output = Vec::new();
                decompressor.decompress(&original_compressed[..], &mut output).unwrap();
                output
            });
        });

        // 测试优化的 LZ77 解压缩
        decompression_group.bench_function("Optimized LZ77", |b| {
            b.iter(|| {
                let decompressor = Lz77OptimizedDecompressor::default();
                let mut output = Vec::new();
                decompressor.decompress(&optimized_compressed[..], &mut output).unwrap();
                output
            });
        });

        // 测试高度优化的 LZ77 解压缩
        decompression_group.bench_function("Highly Optimized LZ77", |b| {
            b.iter(|| {
                let decompressor = Lz77HighlyOptimizedDecompressor::default();
                let mut output = Vec::new();
                decompressor.decompress(&highly_optimized_compressed[..], &mut output).unwrap();
                output
            });
        });

        decompression_group.finish();

        // 计算压缩率
        println!("\n压缩率对比 ({})":, label);
        println!("原始数据大小: {} bytes", data.len());
        println!("原始 LZ77 压缩后: {} bytes (压缩率: {:.2}%)", 
                 original_compressed.len(), 
                 (1.0 - original_compressed.len() as f64 / data.len() as f64) * 100.0);
        println!("优化 LZ77 压缩后: {} bytes (压缩率: {:.2}%)", 
                 optimized_compressed.len(), 
                 (1.0 - optimized_compressed.len() as f64 / data.len() as f64) * 100.0);
        println!("高度优化 LZ77 压缩后: {} bytes (压缩率: {:.2}%)", 
                 highly_optimized_compressed.len(), 
                 (1.0 - highly_optimized_compressed.len() as f64 / data.len() as f64) * 100.0);
    }
}

/// 测试不同线程数对性能的影响
fn threading_performance(c: &mut Criterion) {
    let data = generate_test_data(10 * 1024 * 1024); // 10MB 数据
    
    let mut group = c.benchmark_group("Threading Performance");
    group.measurement_time(Duration::from_secs(15));
    group.sample_size(10);

    // 测试不同线程数
    for threads in &[1, 2, 4, 8, 0] { // 0 表示自动
        group.bench_function(format!("Threads = {}", threads), |b| {
            b.iter(|| {
                let compressor = Lz77HighlyOptimizedCompressor::new(32768, 256, *threads);
                let mut output = Vec::new();
                compressor.compress(&data[..], &mut output).unwrap();
                output
            });
        });
    }

    group.finish();
}

criterion_group!(benches, compression_performance, threading_performance);
criterion_main!(benches);
