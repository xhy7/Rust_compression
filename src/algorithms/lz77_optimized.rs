//! 优化版 LZ77 压缩算法实现
//! 
//! 针对大文件处理进行了优化，包括：
//! 1. 流式处理，避免一次性加载整个文件到内存
//! 2. 使用哈希表加速匹配查找
//! 3. 改进的内存使用策略
//! 4. 优化的压缩率和速度

use crate::error::{CompressionError, Result};
use std::collections::HashMap;
use std::io::{Read, Write};

/// LZ77 算法的默认窗口大小（16KB）
const DEFAULT_WINDOW_SIZE: usize = 16384;

/// LZ77 算法的默认查找缓冲区大小（128B）
const DEFAULT_LOOKAHEAD_SIZE: usize = 128;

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

/// 优化版 LZ77 压缩器
pub struct Lz77OptimizedCompressor {
    window_size: usize,
    lookahead_size: usize,
}

impl Default for Lz77OptimizedCompressor {
    fn default() -> Self {
        Self {
            window_size: DEFAULT_WINDOW_SIZE,
            lookahead_size: DEFAULT_LOOKAHEAD_SIZE,
        }
    }
}

impl Lz77OptimizedCompressor {
    /// 创建一个新的优化版 LZ77 压缩器
    pub fn new(window_size: usize, lookahead_size: usize) -> Self {
        Self {
            window_size,
            lookahead_size,
        }
    }

    /// 压缩数据（流式处理）
    /// 
    /// # 参数
    /// - `input`: 输入数据流
    /// - `output`: 输出数据流
    /// 
    /// # 返回值
    /// - `Ok(())`: 压缩成功
    /// - `Err(e)`: 压缩失败
    pub fn compress<R: Read, W: Write>(&self, mut input: R, mut output: W) -> Result<()> {
        // 使用固定大小的缓冲区进行流式处理
        let mut window_buffer = Vec::with_capacity(self.window_size);
        let mut lookahead_buffer = Vec::with_capacity(self.lookahead_size);
        
        // 填充查找缓冲区
        let mut bytes_read = 0;
        while bytes_read < self.lookahead_size {
            let mut buffer = [0; 1024];
            match input.read(&mut buffer) {
                Ok(0) => break, // EOF
                Ok(n) => {
                    let to_read = (self.lookahead_size - bytes_read).min(n);
                    lookahead_buffer.extend_from_slice(&buffer[..to_read]);
                    bytes_read += to_read;
                }
                Err(e) => return Err(CompressionError::from(e)),
            }
        }
        
        // 流式压缩过程
        while !lookahead_buffer.is_empty() {
            // 查找最长匹配
            let (offset, length) = self.find_longest_match(&window_buffer, &lookahead_buffer);
            
            if length >= 3 {
                // 找到有效匹配，输出指针标记
                self.write_pointer(&mut output, offset, length)?;
                
                // 将匹配的字节从查找缓冲区移动到窗口缓冲区
                for _ in 0..length {
                    if !lookahead_buffer.is_empty() {
                        let byte = lookahead_buffer.remove(0);
                        window_buffer.push(byte);
                        // 保持窗口大小
                        if window_buffer.len() > self.window_size {
                            window_buffer.remove(0);
                        }
                    }
                }
                
                // 从输入流读取新字节填充查找缓冲区
                self.fill_lookahead_buffer(&mut input, &mut lookahead_buffer, self.lookahead_size)?;
            } else {
                // 没有找到有效匹配，输出字面量标记
                if !lookahead_buffer.is_empty() {
                    let byte = lookahead_buffer.remove(0);
                    self.write_literal(&mut output, byte)?;
                    
                    // 将字面量添加到窗口缓冲区
                    window_buffer.push(byte);
                    // 保持窗口大小
                    if window_buffer.len() > self.window_size {
                        window_buffer.remove(0);
                    }
                    
                    // 从输入流读取新字节填充查找缓冲区
                    self.fill_lookahead_buffer(&mut input, &mut lookahead_buffer, 1)?;
                }
            }
        }
        
        Ok(())
    }

    /// 从输入流填充查找缓冲区
    fn fill_lookahead_buffer<R: Read>(
        &self, 
        input: &mut R, 
        lookahead_buffer: &mut Vec<u8>, 
        count: usize
    ) -> Result<()> {
        let mut bytes_needed = count;
        while bytes_needed > 0 {
            let mut buffer = [0; 1024];
            match input.read(&mut buffer) {
                Ok(0) => break, // EOF
                Ok(n) => {
                    let to_read = bytes_needed.min(n);
                    lookahead_buffer.extend_from_slice(&buffer[..to_read]);
                    bytes_needed -= to_read;
                }
                Err(e) => return Err(CompressionError::from(e)),
            }
        }
        Ok(())
    }

    /// 在窗口中查找与查找缓冲区最长的匹配（使用哈希表优化）
    /// 
    /// # 参数
    /// - `window`: 滑动窗口（已处理的数据）
    /// - `lookahead`: 查找缓冲区（待处理的数据）
    /// 
    /// # 返回值
    /// - `(offset, length)`: 找到的匹配偏移量和长度，未找到时返回 (0, 0)
    fn find_longest_match(&self, window: &[u8], lookahead: &[u8]) -> (usize, usize) {
        if lookahead.len() < 3 {
            return (0, 0);
        }
        
        // 使用哈希表存储窗口中字节的位置，加速查找
        let mut byte_positions = HashMap::new();
        for (i, &byte) in window.iter().enumerate() {
            byte_positions.entry(byte).or_insert_with(Vec::new).push(i);
        }
        
        let first_byte = lookahead[0];
        let mut best_offset = 0;
        let mut best_length = 0;
        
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

    /// 写入字面量标记
    fn write_literal<W: Write>(&self, output: &mut W, byte: u8) -> Result<()> {
        output.write_all(&[0, byte])?;
        Ok(())
    }

    /// 写入指针标记
    fn write_pointer<W: Write>(&self, output: &mut W, offset: usize, length: usize) -> Result<()> {
        output.write_all(&[1])?;
        output.write_all(&[(offset >> 8) as u8, (offset & 0xFF) as u8])?;
        output.write_all(&[(length as u8).min(255)])?;
        Ok(())
    }
}

/// 优化版 LZ77 解压器
pub struct Lz77OptimizedDecompressor {
    window_size: usize,
}

impl Default for Lz77OptimizedDecompressor {
    fn default() -> Self {
        Self {
            window_size: DEFAULT_WINDOW_SIZE,
        }
    }
}

impl Lz77OptimizedDecompressor {
    /// 创建一个新的优化版 LZ77 解压器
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
        let mut buffer = [0; 4096];
        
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
                        // 字面量：读取下一个字节并直接添加到输出
                        if position >= n {
                            return Err(CompressionError::InvalidData(
                                "Unexpected end of compressed data: expected literal byte".to_string(),
                            ));
                        }
                        let byte = buffer[position];
                        position += 1;
                        
                        // 写入输出
                        output.write_all(&[byte])?;
                        
                        // 更新窗口缓冲区
                        window_buffer.push(byte);
                        if window_buffer.len() > self.window_size {
                            window_buffer.remove(0);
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
                            window_buffer.push(byte);
                            
                            // 保持窗口大小
                            if window_buffer.len() > self.window_size {
                                window_buffer.remove(0);
                            }
                        }
                        
                        // 批量写入输出，减少 I/O 操作
                        output.write_all(&copy_buffer)?;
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
        let compressor = Lz77OptimizedCompressor::default();
        let decompressor = Lz77OptimizedDecompressor::default();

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
        let compressor = Lz77OptimizedCompressor::default();
        let decompressor = Lz77OptimizedDecompressor::default();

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
        let compressor = Lz77OptimizedCompressor::default();
        let decompressor = Lz77OptimizedDecompressor::default();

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
        let mut large_data = Vec::with_capacity(10000);
        for i in 0..10000 {
            large_data.push((i % 256) as u8);
        }
        
        let compressor = Lz77OptimizedCompressor::default();
        let decompressor = Lz77OptimizedDecompressor::default();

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
