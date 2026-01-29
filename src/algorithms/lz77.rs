//! LZ77 压缩算法实现
//!
//! LZ77 是一种基于滑动窗口的压缩算法，它通过查找重复的字符串来实现压缩。
//! 核心思想是：当找到重复的字符串时，输出一个指向之前出现位置的指针，
//! 而不是重复输出相同的内容。

use crate::error::{CompressionError, Result};
use std::io::{Read, Write};

/// LZ77 算法的默认窗口大小（4KB）
const DEFAULT_WINDOW_SIZE: usize = 4096;

/// LZ77 算法的默认查找缓冲区大小（64B）
const DEFAULT_LOOKAHEAD_SIZE: usize = 64;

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

/// LZ77 压缩器
pub struct Lz77Compressor {
    window_size: usize,
    lookahead_size: usize,
}

impl Default for Lz77Compressor {
    fn default() -> Self {
        Self {
            window_size: DEFAULT_WINDOW_SIZE,
            lookahead_size: DEFAULT_LOOKAHEAD_SIZE,
        }
    }
}

impl Lz77Compressor {
    /// 创建一个新的 LZ77 压缩器
    pub fn new(window_size: usize, lookahead_size: usize) -> Self {
        Self {
            window_size,
            lookahead_size,
        }
    }

    /// 压缩数据
    ///
    /// # 参数
    /// - `input`: 输入数据流
    /// - `output`: 输出数据流
    ///
    /// # 返回值
    /// - `Ok(())`: 压缩成功
    /// - `Err(e)`: 压缩失败
    pub fn compress<R: Read, W: Write>(&self, mut input: R, mut output: W) -> Result<()> {
        // 读取所有输入数据到缓冲区
        let mut data = Vec::new();
        input.read_to_end(&mut data)?;

        // 压缩数据并获取标记序列
        let tokens = self.compress_to_tokens(&data);

        // 将标记序列写入输出
        self.write_tokens(&tokens, &mut output)?;

        Ok(())
    }

    /// 将数据压缩为标记序列
    fn compress_to_tokens(&self, data: &[u8]) -> Vec<Lz77Token> {
        let mut tokens = Vec::new();
        let mut position = 0;

        while position < data.len() {
            // 确定当前窗口的范围
            let window_start = position.saturating_sub(self.window_size);
            let window = &data[window_start..position];

            // 确定查找缓冲区的范围
            let lookahead_end = (position + self.lookahead_size).min(data.len());
            let lookahead = &data[position..lookahead_end];

            // 查找最长匹配
            if let Some((offset, length)) = self.find_longest_match(window, lookahead) {
                // 找到匹配，创建指针标记
                tokens.push(Lz77Token::Pointer(offset, length));
                position += length;
            } else {
                // 没有找到匹配，创建字面量标记
                tokens.push(Lz77Token::Literal(data[position]));
                position += 1;
            }
        }

        tokens
    }

    /// 在窗口中查找与查找缓冲区最长的匹配
    ///
    /// # 参数
    /// - `window`: 滑动窗口（已处理的数据）
    /// - `lookahead`: 查找缓冲区（待处理的数据）
    ///
    /// # 返回值
    /// - `Some((offset, length))`: 找到匹配，返回偏移量和长度
    /// - `None`: 没有找到匹配
    fn find_longest_match(&self, window: &[u8], lookahead: &[u8]) -> Option<(usize, usize)> {
        if lookahead.is_empty() {
            return None;
        }

        let mut best_offset = 0;
        let mut best_length = 0;

        // 遍历窗口中的每个位置，查找匹配
        for (i, &byte) in window.iter().enumerate() {
            // 如果第一个字节匹配，尝试扩展匹配长度
            if byte == lookahead[0] {
                let mut length = 1;

                // 扩展匹配长度，直到超出边界或不匹配
                while length < lookahead.len()
                    && i + length < window.len()
                    && window[i + length] == lookahead[length]
                {
                    length += 1;
                }

                // 更新最佳匹配
                if length > best_length {
                    best_offset = window.len() - i;
                    best_length = length;
                }
            }
        }

        // 只有当匹配长度至少为 3 时才认为是有效的匹配
        // 因为对于短匹配，指针的开销可能大于节省的空间
        if best_length >= 3 {
            Some((best_offset, best_length))
        } else {
            None
        }
    }

    /// 将标记序列写入输出流
    fn write_tokens<W: Write>(&self, tokens: &[Lz77Token], mut output: W) -> Result<()> {
        for token in tokens {
            match token {
                Lz77Token::Literal(byte) => {
                    // 字面量：写入 0 标记位，后跟字节值
                    output.write_all(&[0, *byte])?;
                }
                Lz77Token::Pointer(offset, length) => {
                    // 指针：写入 1 标记位，后跟偏移量和长度
                    // 注意：这里使用简单的编码方式，实际应用中可能需要更高效的编码
                    output.write_all(&[1])?;
                    output.write_all(&[(offset >> 8) as u8, (offset & 0xFF) as u8])?;
                    output.write_all(&[*length as u8])?;
                }
            }
        }
        Ok(())
    }
}

/// LZ77 解压器
#[allow(dead_code)]
pub struct Lz77Decompressor {
    #[allow(dead_code)]
    window_size: usize,
}

impl Default for Lz77Decompressor {
    fn default() -> Self {
        Self {
            window_size: DEFAULT_WINDOW_SIZE,
        }
    }
}

impl Lz77Decompressor {
    /// 创建一个新的 LZ77 解压器
    #[allow(dead_code)]
    pub fn new(window_size: usize) -> Self {
        Self { window_size }
    }

    /// 解压缩数据
    ///
    /// # 参数
    /// - `input`: 输入数据流（压缩数据）
    /// - `output`: 输出数据流（解压缩后的数据）
    ///
    /// # 返回值
    /// - `Ok(())`: 解压缩成功
    /// - `Err(e)`: 解压缩失败
    pub fn decompress<R: Read, W: Write>(&self, mut input: R, mut output: W) -> Result<()> {
        // 读取所有输入数据到缓冲区
        let mut data = Vec::new();
        input.read_to_end(&mut data)?;

        // 解压缩数据
        let decompressed = self.decompress_from_data(&data)?;

        // 写入输出
        output.write_all(&decompressed)?;

        Ok(())
    }

    /// 从压缩数据中解压缩
    fn decompress_from_data(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut decompressed = Vec::new();
        let mut position = 0;

        while position < data.len() {
            // 读取标记位
            let flag = data[position];
            position += 1;

            match flag {
                0 => {
                    // 字面量：读取下一个字节并直接添加到输出
                    if position >= data.len() {
                        return Err(CompressionError::InvalidData(
                            "Unexpected end of compressed data: expected literal byte".to_string(),
                        ));
                    }
                    decompressed.push(data[position]);
                    position += 1;
                }
                1 => {
                    // 指针：读取偏移量和长度，然后从窗口中复制数据
                    if position + 2 >= data.len() {
                        return Err(CompressionError::InvalidData(
                            "Unexpected end of compressed data: expected pointer data".to_string(),
                        ));
                    }

                    let offset = ((data[position] as usize) << 8) | (data[position + 1] as usize);
                    let length = data[position + 2] as usize;
                    position += 3;

                    // 从解压缩后的数据中复制（模拟滑动窗口）
                    // 保存当前长度，避免在循环中因添加数据而导致长度变化
                    let current_len = decompressed.len();
                    let window_pos = current_len - offset;
                    if window_pos >= current_len {
                        return Err(CompressionError::InvalidData(
                            "Invalid offset in compressed data".to_string(),
                        ));
                    }

                    for i in 0..length {
                        decompressed.push(decompressed[window_pos + i]);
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

        Ok(decompressed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compress_decompress() {
        let test_data = b"ABABABABABABABAB";
        let compressor = Lz77Compressor::default();
        let decompressor = Lz77Decompressor::default();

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
        let compressor = Lz77Compressor::default();
        let decompressor = Lz77Decompressor::default();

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
        let compressor = Lz77Compressor::default();
        let decompressor = Lz77Decompressor::default();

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
}
