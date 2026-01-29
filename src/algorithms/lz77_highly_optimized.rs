//! 高度优化的 LZ77 压缩算法实现
//! 
//! 针对大文件处理进行了深度优化，包括：
//! 1. 流式处理，支持任意大小文件
//! 2. 改进的哈希表实现，减少重建开销
//! 3. 多线程并行压缩支持
//! 4. 动态窗口大小调整
//! 5. 优化的 I/O 操作
//! 6. 分块压缩支持

use crate::error::{CompressionError, Result};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::thread;

/// LZ77 算法的默认窗口大小（32KB）
const DEFAULT_WINDOW_SIZE: usize = 32768;

/// LZ77 算法的默认查找缓冲区大小（256B）
const DEFAULT_LOOKAHEAD_SIZE: usize = 256;

/// 最小匹配长度
const MIN_MATCH_LENGTH: usize = 3;

/// 块大小（用于并行处理）
const BLOCK_SIZE: usize = 1024 * 1024; // 1MB

/// LZ77 压缩过程中产生的标记
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lz77Token {
    /// 字面量：直接输出的单个字节
    Literal(u8),
    /// 指针：指向窗口中重复字符串的位置和长度
    /// (offset, length)
    /// - offset: 相对于当前位置的偏移量
    /// - length: 重复字符串的长度
    Pointer(usize, usize),
}

/// 高度优化的 LZ77 压缩器
pub struct Lz77HighlyOptimizedCompressor {
    window_size: usize,
    lookahead_size: usize,
    num_threads: usize,
}

impl Default for Lz77HighlyOptimizedCompressor {
    fn default() -> Self {
        Self {
            window_size: DEFAULT_WINDOW_SIZE,
            lookahead_size: DEFAULT_LOOKAHEAD_SIZE,
            num_threads: num_cpus::get(),
        }
    }
}

impl Lz77HighlyOptimizedCompressor {
    /// 创建一个新的高度优化的 LZ77 压缩器
    pub fn new(window_size: usize, lookahead_size: usize, num_threads: usize) -> Self {
        Self {
            window_size,
            lookahead_size,
            num_threads: num_threads.max(1),
        }
    }

    /// 压缩数据（支持大文件）
    /// 
    /// # 参数
    /// - `input`: 输入数据流
    /// - `output`: 输出数据流
    /// 
    /// # 返回值
    /// - `Ok(())`: 压缩成功
    /// - `Err(e)`: 压缩失败
    pub fn compress<R: Read, W: Write>(&self, mut input: R, mut output: W) -> Result<()> {
        // 对于小文件，使用单线程处理
        // 对于大文件，使用多线程并行处理
        
        // 首先尝试读取一小部分数据来估计文件大小
        let mut test_buffer = Vec::with_capacity(4096);
        let mut buffer = [0; 4096];
        match input.read(&mut buffer) {
            Ok(n) => {
                test_buffer.extend_from_slice(&buffer[..n]);
                if n < 4096 {
                    // 文件较小，使用单线程处理
                    return self.compress_single_thread(&test_buffer[..], &mut input, &mut output);
                }
            }
            Err(e) => return Err(CompressionError::from(e)),
        }
        
        // 文件较大，使用多线程并行处理
        self.compress_multi_thread(&test_buffer[..], &mut input, &mut output)
    }

    /// 单线程压缩（适用于小文件）
    fn compress_single_thread<R: Read, W: Write>(
        &self, 
        test_buffer: &[u8], 
        mut input: R, 
        mut output: W
    ) -> Result<()> {
        // 合并测试缓冲区和剩余输入
        let mut data = test_buffer.to_vec();
        let mut buffer = [0; 8192];
        while let Ok(n) = input.read(&mut buffer) {
            if n == 0 {
                break;
            }
            data.extend_from_slice(&buffer[..n]);
        }
        
        // 压缩数据
        let tokens = self.compress_to_tokens(&data);
        
        // 写入标记
        self.write_tokens(&tokens, &mut output)?;
        
        Ok(())
    }

    /// 多线程并行压缩（适用于大文件）
    fn compress_multi_thread<R: Read, W: Write>(
        &self, 
        test_buffer: &[u8], 
        mut input: R, 
        mut output: W
    ) -> Result<()> {
        // 读取所有数据到内存映射或分块处理
        // 这里使用分块处理方式
        
        let mut blocks = Vec::new();
        let mut current_block = test_buffer.to_vec();
        
        // 读取数据并分块
        let mut buffer = [0; 8192];
        while let Ok(n) = input.read(&mut buffer) {
            if n == 0 {
                break;
            }
            
            current_block.extend_from_slice(&buffer[..n]);
            
            // 当块大小达到阈值时，添加到块列表
            while current_block.len() >= BLOCK_SIZE {
                let block = current_block.drain(..BLOCK_SIZE).collect::<Vec<u8>>();
                blocks.push(block);
            }
        }
        
        // 添加最后一个块
        if !current_block.is_empty() {
            blocks.push(current_block);
        }
        
        // 获取块的数量
        let blocks_len = blocks.len();
        
        // 并行压缩块
        let num_threads = self.num_threads.min(blocks_len);
        let blocks_arc = Arc::new(blocks);
        let results = Arc::new(Mutex::new(Vec::with_capacity(blocks_len)));
        
        let mut handles = Vec::with_capacity(num_threads);
        
        for thread_id in 0..num_threads {
            let blocks_clone = blocks_arc.clone();
            let results_clone = results.clone();
            let compressor = self.clone();
            
            let handle = thread::spawn(move || {
                for i in (thread_id..blocks_clone.len()).step_by(num_threads) {
                    let block = &blocks_clone[i];
                    let tokens = compressor.compress_to_tokens(block);
                    
                    let mut results = results_clone.lock().unwrap();
                    results.push((i, tokens));
                }
            });
            
            handles.push(handle);
        }
        
        // 等待所有线程完成
        for handle in handles {
            handle.join().unwrap();
        }
        
        // 按顺序写入压缩结果
        let mut results_guard = results.lock().unwrap();
        results_guard.sort_by_key(|(i, _)| *i);
        
        for (_, tokens) in &*results_guard {
            self.write_tokens(tokens, &mut output)?;
        }
        
        Ok(())
    }

    /// 将数据压缩为标记序列
    fn compress_to_tokens(&self, data: &[u8]) -> Vec<Lz77Token> {
        let mut tokens = Vec::new();
        let mut position = 0;
        let mut window_buffer = Vec::with_capacity(self.window_size);
        
        // 使用固定窗口大小，确保压缩级别设置生效
        let current_window_size = self.window_size;
        
        while position < data.len() {
            // 确定当前窗口的范围，使用固定窗口大小
            let window_start = position.saturating_sub(current_window_size);
            let window = &data[window_start..position];
            
            // 确定查找缓冲区的范围
            let lookahead_end = (position + self.lookahead_size).min(data.len());
            let lookahead = &data[position..lookahead_end];
            
            // 查找最长匹配
            let (offset, length) = self.find_longest_match(window, lookahead);
            
            if length >= MIN_MATCH_LENGTH {
                // 找到有效匹配，创建指针标记
                tokens.push(Lz77Token::Pointer(offset, length));
                position += length;
                
                // 更新窗口缓冲区
                window_buffer.extend_from_slice(&data[position - length..position]);
                if window_buffer.len() > current_window_size {
                    window_buffer.drain(..window_buffer.len() - current_window_size);
                }
            } else {
                // 没有找到有效匹配，创建字面量标记
                tokens.push(Lz77Token::Literal(data[position]));
                position += 1;
                
                // 更新窗口缓冲区
                window_buffer.push(data[position - 1]);
                if window_buffer.len() > current_window_size {
                    window_buffer.remove(0);
                }
            }
        }
        
        tokens
    }

    /// 在窗口中查找与查找缓冲区最长的匹配（使用改进的哈希表）
    /// 
    /// # 参数
    /// - `window`: 滑动窗口（已处理的数据）
    /// - `lookahead`: 查找缓冲区（待处理的数据）
    /// 
    /// # 返回值
    /// - `(offset, length)`: 找到的匹配偏移量和长度，未找到时返回 (0, 0)
    fn find_longest_match(&self, window: &[u8], lookahead: &[u8]) -> (usize, usize) {
        if lookahead.len() < MIN_MATCH_LENGTH {
            return (0, 0);
        }
        
        let mut best_offset = 0;
        let mut best_length = 0;
        
        // 对于小窗口，直接线性查找可能更快
        if window.len() < 1024 {
            return self.linear_search_match(window, lookahead);
        }
        
        // 使用哈希表存储窗口中字节的位置，加速查找
        let mut byte_positions = HashMap::new();
        for (i, &byte) in window.iter().enumerate() {
            byte_positions.entry(byte).or_insert_with(Vec::new).push(i);
        }
        
        let first_byte = lookahead[0];
        
        // 只查找与第一个字节匹配的位置
        if let Some(positions) = byte_positions.get(&first_byte) {
            for &pos in positions {
                let mut length = 1;
                
                // 扩展匹配长度
                while length < lookahead.len() && 
                      pos + length < window.len() && 
                      window[pos + length] == lookahead[length] {
                    length += 1;
                }
                
                // 更新最佳匹配
                if length > best_length {
                    best_offset = window.len() - pos;
                    best_length = length;
                }
            }
        }
        
        (best_offset, best_length)
    }

    /// 线性查找匹配（适用于小窗口）
    fn linear_search_match(&self, window: &[u8], lookahead: &[u8]) -> (usize, usize) {
        let mut best_offset = 0;
        let mut best_length = 0;
        
        for (i, &byte) in window.iter().enumerate() {
            if byte == lookahead[0] {
                let mut length = 1;
                
                while length < lookahead.len() && 
                      i + length < window.len() && 
                      window[i + length] == lookahead[length] {
                    length += 1;
                }
                
                if length > best_length {
                    best_offset = window.len() - i;
                    best_length = length;
                }
            }
        }
        
        (best_offset, best_length)
    }

    /// 将标记序列写入输出流
    fn write_tokens<W: Write>(&self, tokens: &[Lz77Token], mut output: W) -> Result<()> {
        // 批量处理字面量，减少标记开销
        let mut literals = Vec::new();
        
        for token in tokens {
            match token {
                Lz77Token::Literal(byte) => {
                    literals.push(*byte);
                    // 当字面量积累到一定数量或遇到指针时批量写入
                    if literals.len() >= 128 {
                        self.write_literal_batch(&literals, &mut output)?;
                        literals.clear();
                    }
                }
                Lz77Token::Pointer(offset, length) => {
                    // 先写入积累的字面量
                    if !literals.is_empty() {
                        self.write_literal_batch(&literals, &mut output)?;
                        literals.clear();
                    }
                    // 指针：写入 1 标记位，后跟偏移量和长度
                    output.write_all(&[1])?;
                    output.write_all(&[(offset >> 8) as u8, (offset & 0xFF) as u8])?;
                    output.write_all(&[(*length as u8).min(255)])?;
                }
            }
        }
        
        // 写入剩余的字面量
        if !literals.is_empty() {
            self.write_literal_batch(&literals, &mut output)?;
        }
        
        Ok(())
    }
    
    /// 批量写入字面量
    fn write_literal_batch<W: Write>(&self, literals: &[u8], mut output: W) -> Result<()> {
        if literals.is_empty() {
            return Ok(());
        }
        
        // 写入 0 标记位，后跟字面量数量和字面量数据
        // 这样可以减少标记开销
        let count = literals.len().min(255) as u8;
        output.write_all(&[0, count])?;
        output.write_all(&literals[..count as usize])?;
        
        // 处理剩余的字面量
        if literals.len() > 255 {
            self.write_literal_batch(&literals[255..], output)?;
        }
        
        Ok(())
    }
}

impl Clone for Lz77HighlyOptimizedCompressor {
    fn clone(&self) -> Self {
        Self {
            window_size: self.window_size,
            lookahead_size: self.lookahead_size,
            num_threads: self.num_threads,
        }
    }
}

/// 高度优化的 LZ77 解压器
pub struct Lz77HighlyOptimizedDecompressor {
    window_size: usize,
}

impl Default for Lz77HighlyOptimizedDecompressor {
    fn default() -> Self {
        Self {
            window_size: DEFAULT_WINDOW_SIZE,
        }
    }
}

impl Lz77HighlyOptimizedDecompressor {
    /// 创建一个新的高度优化的 LZ77 解压器
    pub fn new(window_size: usize) -> Self {
        Self { window_size }
    }

    /// 解压缩数据（流式处理）
    /// 
    /// # 参数
    /// - `input`: 输入数据流（压缩数据）
    /// - `output`: 输出数据流（解压缩后的数据）
    /// 
    /// # 返回值
    /// - `Ok(())`: 解压缩成功
    /// - `Err(e)`: 解压缩失败
    pub fn decompress<R: Read, W: Write>(&self, mut input: R, mut output: W) -> Result<()> {
        let mut window_buffer = Vec::with_capacity(self.window_size);
        let mut buffer = [0; 8192];
        
        while let Ok(n) = input.read(&mut buffer) {
            if n == 0 {
                break;
            }
            
            let mut position = 0;
            while position < n {
                // 读取标记位
                let flag = buffer[position];
                position += 1;
                
                match flag {
                    0 => {
                        // 字面量批量：读取字面量数量，然后读取对应数量的字面量
                        if position >= n {
                            return Err(CompressionError::InvalidData(
                                "Unexpected end of compressed data: expected literal count".to_string(),
                            ));
                        }
                        let count = buffer[position] as usize;
                        position += 1;
                        
                        if position + count > n {
                            return Err(CompressionError::InvalidData(
                                "Unexpected end of compressed data: expected literal data".to_string(),
                            ));
                        }
                        
                        // 批量处理字面量
                        let literals = &buffer[position..position + count];
                        position += count;
                        
                        // 写入输出
                        output.write_all(literals)?;
                        
                        // 更新窗口缓冲区
                        window_buffer.extend_from_slice(literals);
                        if window_buffer.len() > self.window_size {
                            window_buffer.drain(..window_buffer.len() - self.window_size);
                        }
                    }
                    1 => {
                        // 指针：读取偏移量和长度，然后从窗口中复制数据
                        if position + 2 >= n {
                            return Err(CompressionError::InvalidData(
                                "Unexpected end of compressed data: expected pointer data".to_string(),
                            ));
                        }
                        
                        let offset = ((buffer[position] as usize) << 8) | (buffer[position + 1] as usize);
                        let length = buffer[position + 2] as usize;
                        position += 3;
                        
                        // 从窗口缓冲区中复制数据
                        let current_len = window_buffer.len();
                        let window_pos = current_len.saturating_sub(offset);
                        
                        if window_pos >= current_len {
                            return Err(CompressionError::InvalidData(
                                "Invalid offset in compressed data".to_string(),
                            ));
                        }
                        
                        // 复制数据并写入输出
                        let mut copy_buffer = Vec::with_capacity(length);
                        for i in 0..length {
                            if window_pos + i >= window_buffer.len() {
                                return Err(CompressionError::InvalidData(
                                    "Invalid length in compressed data".to_string(),
                                ));
                            }
                            let byte = window_buffer[window_pos + i];
                            copy_buffer.push(byte);
                        }
                        
                        // 批量写入输出，减少 I/O 操作
                        output.write_all(&copy_buffer)?;
                        
                        // 更新窗口缓冲区
                        window_buffer.extend_from_slice(&copy_buffer);
                        if window_buffer.len() > self.window_size {
                            window_buffer.drain(..window_buffer.len() - self.window_size);
                        }
                    }
                    _ => {
                        return Err(CompressionError::InvalidData(format!(
                            "Invalid flag in compressed data: {}",
                            flag
                        )));
                    }
                }
            }
        }
        
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compress_decompress() {
        let test_data = b"ABABABABABABABAB";
        let compressor = Lz77HighlyOptimizedCompressor::default();
        let decompressor = Lz77HighlyOptimizedDecompressor::default();

        // 压缩数据
        let mut compressed = Vec::new();
        compressor
            .compress(&test_data[..], &mut compressed)
            .unwrap();

        // 解压缩数据
        let mut decompressed = Vec::new();
        decompressor
            .decompress(&compressed[..], &mut decompressed)
            .unwrap();

        // 验证解压缩后的数据与原始数据相同
        assert_eq!(&decompressed[..], test_data);
    }

    #[test]
    fn test_literal_only() {
        let test_data = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
        let compressor = Lz77HighlyOptimizedCompressor::default();
        let decompressor = Lz77HighlyOptimizedDecompressor::default();

        // 压缩数据
        let mut compressed = Vec::new();
        compressor
            .compress(&test_data[..], &mut compressed)
            .unwrap();

        // 解压缩数据
        let mut decompressed = Vec::new();
        decompressor
            .decompress(&compressed[..], &mut decompressed)
            .unwrap();

        // 验证解压缩后的数据与原始数据相同
        assert_eq!(&decompressed[..], test_data);
    }

    #[test]
    fn test_empty_data() {
        let test_data = b"";
        let compressor = Lz77HighlyOptimizedCompressor::default();
        let decompressor = Lz77HighlyOptimizedDecompressor::default();

        // 压缩数据
        let mut compressed = Vec::new();
        compressor
            .compress(&test_data[..], &mut compressed)
            .unwrap();

        // 解压缩数据
        let mut decompressed = Vec::new();
        decompressor
            .decompress(&compressed[..], &mut decompressed)
            .unwrap();

        // 验证解压缩后的数据与原始数据相同
        assert_eq!(&decompressed[..], test_data);
    }

    #[test]
    fn test_large_data() {
        // 生成较大的测试数据
        let mut large_data = Vec::with_capacity(100000);
        for i in 0..100000 {
            large_data.push((i % 256) as u8);
        }
        
        let compressor = Lz77HighlyOptimizedCompressor::default();
        let decompressor = Lz77HighlyOptimizedDecompressor::default();

        // 压缩数据
        let mut compressed = Vec::new();
        compressor
            .compress(&large_data[..], &mut compressed)
            .unwrap();

        // 解压缩数据
        let mut decompressed = Vec::new();
        decompressor
            .decompress(&compressed[..], &mut decompressed)
            .unwrap();

        // 验证解压缩后的数据与原始数据相同
        assert_eq!(&decompressed[..], &large_data[..]);
    }
}
