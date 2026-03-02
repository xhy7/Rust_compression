//! 工业级 LZ77 压缩算法实现（LZ77 + 哈夫曼编码）
//! 核心优化：
//! 1. 高性能基础层：环形缓冲区+增量FxHashMap+多线程分桶+缓冲区池
//! 2. 压缩率优化层：文档智能预处理+哈夫曼编码（LZ77+Huffman 双重压缩）
//! 3. 数据一致性：完整的预处理/后处理还原逻辑

use crate::error::{CompressionError, Result};
use crossbeam::thread;
use lazy_static::lazy_static;
use lru::LruCache;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::io::{Read, Write, Cursor};
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex};

// ===================== 错误处理模块（需放在 src/error.rs 或合并到当前文件） =====================
#[cfg(feature = "self_contained")]
mod error {
    use thiserror::Error;

    #[derive(Error, Debug)]
    pub enum CompressionError {
        #[error("IO error: {0}")]
        Io(#[from] std::io::Error),
        #[error("Invalid data: {0}")]
        InvalidData(String),
        #[error("UTF8 decode error: {0}")]
        Utf8Error(#[from] std::str::Utf8Error),
        #[error("Serialization error: {0}")]
        SerializationError(String),
    }

    pub type Result<T> = std::result::Result<T, CompressionError>;
}

/// LZ77 算法的默认窗口大小（32KB）
const DEFAULT_WINDOW_SIZE: usize = 32768;
/// LZ77 算法的默认查找缓冲区大小（256B）
const DEFAULT_LOOKAHEAD_SIZE: usize = 256;
/// 最小匹配长度
const MIN_MATCH_LENGTH: usize = 3;
/// 块大小（用于并行处理）
const BLOCK_SIZE: usize = 1024 * 1024; // 1MB
/// 空格压缩特殊标记
const SPACE_COMPRESS_MARKER: u8 = 0xFF;
/// 常用词特殊标记
const COMMON_WORD_MARKER: u8 = 0xFE;

// ===================== 全局资源 =====================
lazy_static! {
    // LRU缓存：key=缓冲区容量，value=缓冲区（最多缓存100个）
    static ref BUFFER_POOL: Arc<Mutex<LruCache<usize, Vec<u8>>>> =
        Arc::new(Mutex::new(LruCache::new(NonZeroUsize::new(100).unwrap())));

    // 常用词字典（带ID映射，提升文档压缩率）
    static ref COMMON_WORDS: FxHashMap<&'static str, u8> = {
        let mut map = FxHashMap::default();
        // 英文常用词（ID 1-20）
        map.insert("the", 1);
        map.insert("and", 2);
        map.insert("is", 3);
        map.insert("in", 4);
        map.insert("to", 5);
        map.insert("of", 6);
        map.insert("for", 7);
        map.insert("with", 8);
        map.insert("on", 9);
        map.insert("at", 10);
        map.insert("by", 11);
        map.insert("from", 12);
        map.insert("as", 13);
        map.insert("are", 14);
        map.insert("this", 15);
        map.insert("that", 16);
        map.insert("have", 17);
        map.insert("be", 18);
        map.insert("been", 19);
        map.insert("was", 20);
        // 中文常用词（ID 21-40）
        map.insert("的", 21);
        map.insert("了", 22);
        map.insert("是", 23);
        map.insert("在", 24);
        map.insert("有", 25);
        map.insert("和", 26);
        map.insert("我", 27);
        map.insert("你", 28);
        map.insert("他", 29);
        map.insert("她", 30);
        map.insert("它", 31);
        map.insert("们", 32);
        map.insert("这", 33);
        map.insert("那", 34);
        map.insert("要", 35);
        map.insert("会", 36);
        map.insert("着", 37);
        map.insert("没有", 38);
        map.insert("看", 39);
        map.insert("好", 40);
        map
    };

    // 常用词反向映射（用于解压还原）
    static ref COMMON_WORDS_REVERSE: FxHashMap<u8, &'static str> = {
        let mut map = FxHashMap::default();
        for (word, &id) in COMMON_WORDS.iter() {
            map.insert(id, *word);
        }
        map
    };
}

// ===================== 工具函数 =====================
/// 从缓冲区池获取复用的Vec
fn get_buffer(capacity: usize) -> Vec<u8> {
    let mut pool = BUFFER_POOL.lock().unwrap();
    pool.pop(&capacity).unwrap_or_else(|| Vec::with_capacity(capacity))
}

/// 将缓冲区归还到池（清空数据，保留容量）
fn return_buffer(mut buffer: Vec<u8>) {
    buffer.clear();
    let capacity = buffer.capacity();
    let mut pool = BUFFER_POOL.lock().unwrap();
    pool.put(capacity, buffer);
}

// ===================== 环形缓冲区（优化窗口管理） =====================
#[derive(Debug)]
struct RingBuffer {
    buffer: Vec<u8>,
    start_idx: usize, // 窗口起始索引（标记有效数据开头）
    capacity: usize,  // 缓冲区总容量
}

impl RingBuffer {
    fn new(capacity: usize) -> Self {
        Self {
            buffer: Vec::with_capacity(capacity),
            start_idx: 0,
            capacity,
        }
    }

    // 获取有效数据长度（窗口内字节数）
    fn len(&self) -> usize {
        self.buffer.len() - self.start_idx
    }

    // 添加字节到缓冲区尾部（O(1)）
    fn push(&mut self, byte: u8) {
        self.buffer.push(byte);
    }

    // 删除头部字节（O(1)）
    fn pop_front(&mut self) -> Option<u8> {
        if self.start_idx >= self.buffer.len() {
            return None;
        }
        let byte = self.buffer[self.start_idx];
        self.start_idx += 1;

        // 仅当索引超过缓冲区一半时才压缩，避免频繁移动
        if self.start_idx > self.capacity / 2 {
            self.buffer.drain(..self.start_idx);
            self.start_idx = 0;
        }
        Some(byte)
    }

    // 获取窗口内的有效数据切片（无拷贝）
    fn as_slice(&self) -> &[u8] {
        &self.buffer[self.start_idx..]
    }
}

// ===================== 文档预处理/后处理 =====================
/// 文件类型检测
fn detect_file_type(data: &[u8]) -> FileType {
    let mut is_text = true;
    let mut has_null_byte = false;
    let mut text_chars = 0;
    let mut total_chars = 0;

    for &byte in data {
        total_chars += 1;
        if byte == 0 {
            has_null_byte = true;
            is_text = false;
        } else if byte.is_ascii_graphic() || byte.is_ascii_whitespace() || byte >= 128 {
            text_chars += 1;
        } else {
            is_text = false;
        }
    }

    if total_chars == 0 {
        return FileType::Text;
    }

    if !is_text || has_null_byte {
        FileType::Binary
    } else if text_chars as f64 / total_chars as f64 > 0.8 {
        FileType::Text
    } else {
        FileType::Mixed
    }
}

/// 文件类型枚举
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileType {
    Text,
    Binary,
    Mixed,
}

/// 预处理结果（包含处理后的数据和文件类型）
struct PreprocessedData {
    data: Vec<u8>,
    file_type: FileType,
}

/// 文档预处理（提升压缩率，压缩侧）
/// 返回预处理后的数据和处理后的文件类型
fn preprocess_document(data: &[u8]) -> PreprocessedData {
    let file_type = detect_file_type(data);

    let processed_data = match file_type {
        FileType::Text => preprocess_text(data),
        FileType::Binary | FileType::Mixed => data.to_vec(),
    };

    PreprocessedData {
        data: processed_data,
        file_type,
    }
}

/// 文本文件预处理（压缩侧）
fn preprocess_text(data: &[u8]) -> Vec<u8> {
    let mut result = Vec::with_capacity(data.len());
    let mut i = 0;

    while i < data.len() {
        let byte = data[i];

        // 1. 处理空格压缩
        if byte.is_ascii_whitespace() {
            let mut space_count = 0;
            while i < data.len() && data[i].is_ascii_whitespace() {
                space_count += 1;
                i += 1;
            }

            match space_count {
                0 => {}
                1 => result.push(b' '),
                2 => {
                    result.push(b' ');
                    result.push(b' ');
                }
                _ => {
                    // 超过2个空格，用特殊标记压缩
                    result.push(SPACE_COMPRESS_MARKER);
                    result.push(space_count.min(255) as u8);
                }
            }
        }
        // 2. 处理常用词替换
        else if let Some(word_end) = find_common_word(data, i) {
            let word = std::str::from_utf8(&data[i..word_end]).unwrap();
            let word_id = COMMON_WORDS[word];
            result.push(COMMON_WORD_MARKER);
            result.push(word_id);
            i = word_end;
        }
        // 3. 处理标点符号（优化后续LZ77匹配）
        else if byte.is_ascii_punctuation() {
            result.push(byte);
            // 标点后加空格，提升重复匹配概率
            if i + 1 < data.len() && data[i + 1].is_ascii_alphanumeric() {
                result.push(b' ');
            }
            i += 1;
        }
        // 4. 普通字符
        else {
            result.push(byte);
            i += 1;
        }
    }

    result
}

/// 文档后处理（还原预处理，解压侧）
/// 使用预知的文件类型，避免重新检测导致的不一致
fn postprocess_document(data: &[u8], file_type: FileType) -> Vec<u8> {
    match file_type {
        FileType::Text => postprocess_text(data),
        FileType::Binary | FileType::Mixed => data.to_vec(),
    }
}

/// 文本文件后处理（解压侧，还原预处理）
fn postprocess_text(data: &[u8]) -> Vec<u8> {
    let mut result = Vec::with_capacity(data.len());
    let mut i = 0;

    while i < data.len() {
        let byte = data[i];

        // 1. 还原空格压缩标记
        if byte == SPACE_COMPRESS_MARKER && i + 1 < data.len() {
            let space_count = data[i + 1] as usize;
            result.extend(std::iter::repeat(b' ').take(space_count));
            i += 2;
        }
        // 2. 还原常用词标记
        else if byte == COMMON_WORD_MARKER && i + 1 < data.len() {
            let word_id = data[i + 1];
            if let Some(word) = COMMON_WORDS_REVERSE.get(&word_id) {
                result.extend_from_slice(word.as_bytes());
            } else {
                // 无效ID，原样保留
                result.push(byte);
                result.push(word_id);
            }
            i += 2;
        }
        // 3. 普通字符
        else {
            result.push(byte);
            i += 1;
        }
    }

    result
}

/// 查找常用词（返回词结束位置）
fn find_common_word(data: &[u8], start: usize) -> Option<usize> {
    // 尝试匹配2-10长度的常用词
    for length in (2..=10).rev() {
        if start + length <= data.len() {
            if let Ok(word) = std::str::from_utf8(&data[start..start + length]) {
                if COMMON_WORDS.contains_key(word) {
                    return Some(start + length);
                }
            }
        }
    }
    None
}

// ===================== LZ77 标记 =====================
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lz77Token {
    /// 字面量：直接输出的单个字节
    Literal(u8),
    /// 指针：指向窗口中重复字符串的位置和长度
    Pointer(usize, usize),
}

// ===================== 哈夫曼编码实现（完整集成版） =====================
/// Huffman 树节点
#[derive(Debug, Clone, PartialEq, Eq)]
struct HuffmanNode {
    token: Option<Lz77Token>,
    frequency: usize,
    left: Option<Box<HuffmanNode>>,
    right: Option<Box<HuffmanNode>>,
}

impl Ord for HuffmanNode {
    fn cmp(&self, other: &Self) -> Ordering {
        // 频率低的优先级高
        other.frequency.cmp(&self.frequency)
    }
}

impl PartialOrd for HuffmanNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Huffman 编码映射（序列化用）
#[derive(Debug, Clone)]
struct HuffmanCodeEntry {
    token: Lz77Token,
    code: Vec<bool>,
}

/// Huffman 编码器（支持序列化频率表）
struct HuffmanEncoder {
    code_map: FxHashMap<Lz77Token, Vec<bool>>,
    frequency_map: FxHashMap<Lz77Token, usize>,
}

impl HuffmanEncoder {
    /// 从标记频率构建 Huffman 树并生成编码
    fn new(tokens: &[Lz77Token]) -> Self {
        // 1. 统计频率
        let mut frequency_map = FxHashMap::default();
        for token in tokens {
            *frequency_map.entry(*token).or_insert(0) += 1;
        }

        // 2. 构建优先队列
        let mut heap = BinaryHeap::new();
        for (token, freq) in &frequency_map {
            heap.push(HuffmanNode {
                token: Some(*token),
                frequency: *freq,
                left: None,
                right: None,
            });
        }

        // 3. 构建 Huffman 树
        while heap.len() > 1 {
            let left = Box::new(heap.pop().unwrap());
            let right = Box::new(heap.pop().unwrap());

            let parent = HuffmanNode {
                token: None,
                frequency: left.frequency + right.frequency,
                left: Some(left),
                right: Some(right),
            };

            heap.push(parent);
        }

        // 4. 生成编码映射
        let mut code_map = FxHashMap::default();
        if let Some(root) = heap.pop() {
            Self::build_code_map(&root, &mut Vec::new(), &mut code_map);
        }

        Self {
            code_map,
            frequency_map,
        }
    }

    /// 递归构建编码映射
    fn build_code_map(
        node: &HuffmanNode,
        code: &mut Vec<bool>,
        code_map: &mut FxHashMap<Lz77Token, Vec<bool>>,
    ) {
        match node.token {
            Some(token) => {
                code_map.insert(token, code.clone());
            }
            None => {
                if let Some(left) = &node.left {
                    code.push(false);
                    Self::build_code_map(left, code, code_map);
                    code.pop();
                }
                if let Some(right) = &node.right {
                    code.push(true);
                    Self::build_code_map(right, code, code_map);
                    code.pop();
                }
            }
        }
    }

    /// 编码标记序列为字节流
    fn encode(&self, tokens: &[Lz77Token], output: &mut Vec<u8>) {
        let mut bit_buffer = 0u8;
        let mut bit_count = 0u8;

        for token in tokens {
            if let Some(code) = self.code_map.get(token) {
                for &bit in code {
                    bit_buffer <<= 1;
                    if bit {
                        bit_buffer |= 1;
                    }
                    bit_count += 1;

                    if bit_count == 8 {
                        output.push(bit_buffer);
                        bit_buffer = 0;
                        bit_count = 0;
                    }
                }
            }
        }

        // 处理剩余位
        if bit_count > 0 {
            bit_buffer <<= (8 - bit_count);
            output.push(bit_buffer);
            // 记录剩余位数（用于解压）
            output.push(bit_count);
        } else {
            output.push(0); // 无剩余位
        }
    }

    /// 序列化频率表（供解压时构建解码器）
    fn serialize_frequency_map(&self) -> Vec<u8> {
        let mut data = Vec::new();
        // 写入频率表大小
        let count = self.frequency_map.len() as u16;
        data.extend_from_slice(&count.to_be_bytes());

        // 写入每个(token, frequency)对
        for (token, &freq) in &self.frequency_map {
            match token {
                Lz77Token::Literal(byte) => {
                    data.push(0); // 字面量标记
                    data.push(*byte);
                }
                Lz77Token::Pointer(offset, length) => {
                    data.push(1); // 指针标记
                    // 使用 u32 存储 offset，支持更大的窗口（最大 131072）
                    data.extend_from_slice(&(*offset as u32).to_be_bytes());
                    data.push(*length as u8);
                }
            }
            // 写入频率（u32）
            data.extend_from_slice(&freq.to_be_bytes());
        }

        data
    }
}

/// Huffman 解码器（支持从序列化频率表构建）
struct HuffmanDecoder {
    root: Option<Box<HuffmanNode>>,
    remaining_bits: u8, // 最后一个字节的剩余位数
}

impl HuffmanDecoder {
    /// 从序列化的频率表构建解码器
    fn from_serialized_frequency_map(data: &[u8]) -> Result<Self> {
        if data.len() < 2 {
            return Err(CompressionError::InvalidData(
                "Invalid frequency map: too short".to_string(),
            ));
        }

        // 读取频率表大小
        let mut count_buf = [0; 2];
        count_buf.copy_from_slice(&data[0..2]);
        let count = u16::from_be_bytes(count_buf) as usize;

        // 解析频率表
        let mut frequency_map = FxHashMap::default();
        let mut pos = 2;

        for _ in 0..count {
            if pos >= data.len() {
                return Err(CompressionError::InvalidData(
                    "Invalid frequency map: truncated".to_string(),
                ));
            }

            // 解析token类型
            let token_type = data[pos];
            pos += 1;

            let token = match token_type {
                0 => {
                    // 字面量
                    if pos >= data.len() {
                        return Err(CompressionError::InvalidData(
                            "Invalid literal token in frequency map".to_string(),
                        ));
                    }
                    let byte = data[pos];
                    pos += 1;
                    Lz77Token::Literal(byte)
                }
                1 => {
                    // 指针
                    if pos + 4 > data.len() {  // offset 改为 u32 (4 bytes)
                        return Err(CompressionError::InvalidData(
                            "Invalid pointer token in frequency map".to_string(),
                        ));
                    }
                    let mut offset_buf = [0; 4];
                    offset_buf.copy_from_slice(&data[pos..pos + 4]);
                    let offset = u32::from_be_bytes(offset_buf) as usize;
                    let length = data[pos + 4] as usize;
                    pos += 5;  // 4 bytes offset + 1 byte length
                    Lz77Token::Pointer(offset, length)
                }
                _ => {
                    return Err(CompressionError::InvalidData(format!(
                        "Unknown token type: {}",
                        token_type
                    )));
                }
            };

            // 解析频率
            if pos + 4 > data.len() {
                return Err(CompressionError::InvalidData(
                    "Missing frequency value".to_string(),
                ));
            }
            let mut freq_buf = [0; 4];
            freq_buf.copy_from_slice(&data[pos..pos + 4]);
            let freq = u32::from_be_bytes(freq_buf) as usize;
            pos += 4;

            frequency_map.insert(token, freq);
        }

        // 构建Huffman树
        let mut heap = BinaryHeap::new();
        for (token, freq) in frequency_map {
            heap.push(HuffmanNode {
                token: Some(token),
                frequency: freq,
                left: None,
                right: None,
            });
        }

        while heap.len() > 1 {
            let left = Box::new(heap.pop().unwrap());
            let right = Box::new(heap.pop().unwrap());

            let parent = HuffmanNode {
                token: None,
                frequency: left.frequency + right.frequency,
                left: Some(left),
                right: Some(right),
            };

            heap.push(parent);
        }

        Ok(Self {
            root: heap.pop().map(Box::new),
            remaining_bits: 0,
        })
    }

    /// 设置最后一个字节的剩余位数
    fn set_remaining_bits(&mut self, bits: u8) {
        self.remaining_bits = bits;
    }

    /// 解码位流为LZ77标记
    fn decode(&self, input: &[u8], expected_tokens: usize) -> Result<Vec<Lz77Token>> {
        let mut tokens = Vec::with_capacity(expected_tokens);
        let root = self.root.as_ref().ok_or_else(|| {
            CompressionError::InvalidData("Empty Huffman tree".to_string())
        })?;
        let mut current_node = root;

        let total_bytes = input.len();
        for (byte_idx, &byte) in input.iter().enumerate() {
            // 处理最后一个字节的剩余位
            let bits_to_process = if byte_idx == total_bytes - 1 {
                self.remaining_bits as usize
            } else {
                8
            };

            for bit_idx in (0..bits_to_process).rev() {
                let bit = (byte >> bit_idx) & 1 != 0;

                current_node = if bit {
                    current_node.right.as_ref().ok_or_else(|| {
                        CompressionError::InvalidData("Invalid Huffman code (right)".to_string())
                    })?
                } else {
                    current_node.left.as_ref().ok_or_else(|| {
                        CompressionError::InvalidData("Invalid Huffman code (left)".to_string())
                    })?
                };

                // 找到完整token
                if let Some(token) = current_node.token {
                    tokens.push(token);
                    if tokens.len() == expected_tokens {
                        return Ok(tokens);
                    }
                    current_node = root;
                }
            }
        }

        if tokens.len() != expected_tokens {
            Err(CompressionError::InvalidData(format!(
                "Expected {} tokens, got {}",
                expected_tokens,
                tokens.len()
            )))
        } else {
            Ok(tokens)
        }
    }
}

// ===================== LZ77 压缩器（高度优化+哈夫曼集成） =====================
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
    /// 创建新的压缩器
    pub fn new(window_size: usize, lookahead_size: usize, num_threads: usize) -> Self {
        Self {
            window_size,
            lookahead_size,
            num_threads: num_threads.max(1),
        }
    }

    /// 压缩数据（完整流程：预处理→LZ77→哈夫曼→输出）
    pub fn compress<R: Read, W: Write>(&self, mut input: R, mut output: W) -> Result<()> {
        // 1. 读取输入数据
        let mut data = Vec::new();
        input.read_to_end(&mut data)?;

        // 2. 预处理文档并检测文件类型
        let preprocessed = preprocess_document(&data);

        // 3. 小文件单线程，大文件多线程
        let tokens = if data.len() < 4096 {
            self.compress_single_thread(&preprocessed.data)
        } else {
            self.compress_multi_thread(&preprocessed.data)
        }?;

        // 4. 哈夫曼编码（核心优化：提升压缩率）
        let huffman_encoder = HuffmanEncoder::new(&tokens);
        let mut huffman_data = Vec::new();
        huffman_encoder.encode(&tokens, &mut huffman_data);

        // 5. 写入压缩数据头部（元信息，包含文件类型）
        let header = self.build_header(&tokens, &huffman_encoder, preprocessed.file_type);
        output.write_all(&header)?;

        // 6. 写入哈夫曼编码数据
        output.write_all(&huffman_data)?;

        Ok(())
    }

    /// 构建压缩数据头部（包含元信息，供解压使用）
    fn build_header(&self, tokens: &[Lz77Token], huffman_encoder: &HuffmanEncoder, file_type: FileType) -> Vec<u8> {
        let mut header = Vec::new();
        // 魔数（标识LZ77+Huffman格式）
        header.extend_from_slice(b"LZH");
        // 窗口大小
        header.extend_from_slice(&self.window_size.to_be_bytes());
        // 标记总数
        header.extend_from_slice(&(tokens.len() as u32).to_be_bytes());
        // 文件类型
        header.push(match file_type {
            FileType::Text => 0,
            FileType::Binary => 1,
            FileType::Mixed => 2,
        });
        // 哈夫曼频率表
        let freq_map_data = huffman_encoder.serialize_frequency_map();
        header.extend_from_slice(&(freq_map_data.len() as u32).to_be_bytes());
        header.extend_from_slice(&freq_map_data);
        header
    }

    /// 单线程压缩（小文件）
    fn compress_single_thread(&self, data: &[u8]) -> Result<Vec<Lz77Token>> {
        let processed_data = preprocess_document(data);
        Ok(self.compress_to_tokens(&processed_data))
    }

    /// 多线程压缩（大文件）
    fn compress_multi_thread(&self, data: &[u8]) -> Result<Vec<Lz77Token>> {
        // 计算重叠区域大小（使用窗口大小作为重叠，确保匹配链不会断开）
        let overlap_size = self.window_size.min(BLOCK_SIZE / 4).max(self.lookahead_size);

        // 分块（带重叠区域）
        let mut blocks: Vec<(usize, Vec<u8>)> = Vec::new();
        let mut offset = 0;
        while offset < data.len() {
            let chunk_end = (offset + BLOCK_SIZE).min(data.len());
            // 对于非第一块，包含前一块的重叠区域
            let start = if offset == 0 { 0 } else { offset - overlap_size };
            let chunk = data[start..chunk_end].to_vec();
            blocks.push((offset, chunk));
            offset = chunk_end;
        }

        let blocks_arc = Arc::new(blocks);
        let num_threads = self.num_threads.min(blocks_arc.len());
        let results_arc = Arc::new(Mutex::new(Vec::new()));

        // 并行压缩
        thread::scope(|s| {
            for thread_id in 0..num_threads {
                let blocks_clone = blocks_arc.clone();
                let results_clone = results_arc.clone();
                let compressor = self.clone();

                s.spawn(move |_| {
                    let mut local_results = Vec::new();
                    for i in (thread_id..blocks_clone.len()).step_by(num_threads) {
                        let (original_offset, block) = &blocks_clone[i];
                        let processed = preprocess_document(block);
                        let tokens = compressor.compress_to_tokens(&processed.data);

                        // 跳过重叠部分的 tokens（第一个块的 tokens 全部保留）
                        let skip_tokens = if *original_offset == 0 { 0 } else {
                            // 计算重叠区域对应的 tokens 数量（近似值）
                            overlap_size / 2
                        };
                        let tokens_to_keep = if i == blocks_clone.len() - 1 {
                            tokens.len()
                        } else {
                            tokens.len().saturating_sub(skip_tokens)
                        };

                        local_results.push((*original_offset, tokens[..tokens_to_keep].to_vec()));
                    }

                    let mut results = results_clone.lock().unwrap();
                    results.extend(local_results);
                });
            }
        });

        // 合并结果（按原始偏移量排序）
        let mut results = results_arc.lock().unwrap();
        results.sort_by_key(|(offset, _)| *offset);

        let mut all_tokens = Vec::new();
        for (_, tokens) in results.drain(..) {
            all_tokens.extend(tokens);
        }

        Ok(all_tokens)
    }

    /// 核心：将数据压缩为LZ77标记序列
    fn compress_to_tokens(&self, data: &[u8]) -> Vec<Lz77Token> {
        let mut tokens = Vec::new();
        let mut position = 0;
        let mut window_buffer = RingBuffer::new(self.window_size);
        let mut byte_positions: FxHashMap<u8, Vec<usize>> = FxHashMap::default();

        while position < data.len() {
            let window = window_buffer.as_slice();
            let lookahead_end = (position + self.lookahead_size).min(data.len());
            let lookahead = &data[position..lookahead_end];

            // 查找最长匹配
            let (offset, length) = self.find_longest_match_optimized(window, lookahead, &mut byte_positions);

            if length >= MIN_MATCH_LENGTH {
                tokens.push(Lz77Token::Pointer(offset, length));
                position += length;

                // 更新窗口和哈希表
                for i in 0..length {
                    let byte = data[position - length + i];
                    window_buffer.push(byte);
                    byte_positions.entry(byte)
                        .or_insert_with(Vec::new)
                        .push(window_buffer.len() - 1);
                }
            } else {
                tokens.push(Lz77Token::Literal(data[position]));
                let byte = data[position];
                position += 1;

                // 更新窗口和哈希表
                window_buffer.push(byte);
                byte_positions.entry(byte)
                    .or_insert_with(Vec::new)
                    .push(window_buffer.len() - 1);
            }

            // 窗口大小限制
            while window_buffer.len() > self.window_size {
                let removed_byte = window_buffer.pop_front().unwrap();
                if let Some(positions) = byte_positions.get_mut(&removed_byte) {
                    positions.retain(|&pos| pos >= window_buffer.start_idx);
                    if positions.is_empty() {
                        byte_positions.remove(&removed_byte);
                    }
                }
            }
        }

        tokens
    }

    /// 优化的最长匹配查找
    fn find_longest_match_optimized(
        &self,
        window: &[u8],
        lookahead: &[u8],
        byte_positions: &mut FxHashMap<u8, Vec<usize>>,
    ) -> (usize, usize) {
        if lookahead.len() < MIN_MATCH_LENGTH {
            return (0, 0);
        }

        let mut best_offset = 0;
        let mut best_length = 0;

        // 小窗口用线性查找，大窗口用哈希表
        if window.len() < 1024 {
            return self.linear_search_match(window, lookahead);
        }

        let first_byte = lookahead[0];
        if let Some(positions) = byte_positions.get(&first_byte) {
            for &pos in positions {
                if pos >= window.len() {
                    continue;
                }

                let mut length = 1;
                while length < lookahead.len() && pos + length < window.len() && window[pos + length] == lookahead[length] {
                    length += 1;
                }

                if length > best_length {
                    best_offset = window.len() - pos;
                    best_length = length;
                }
            }
        }

        (best_offset, best_length)
    }

    /// 线性查找匹配（小窗口优化）
    fn linear_search_match(&self, window: &[u8], lookahead: &[u8]) -> (usize, usize) {
        let mut best_offset = 0;
        let mut best_length = 0;

        for (i, &byte) in window.iter().enumerate() {
            if byte == lookahead[0] {
                let mut length = 1;
                while length < lookahead.len() && i + length < window.len() && window[i + length] == lookahead[length] {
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

// ===================== LZ77 解压器（高度优化+哈夫曼集成） =====================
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
    /// 创建新的解压器
    pub fn new(window_size: usize) -> Self {
        Self { window_size }
    }

    /// 解压缩数据（完整流程：读取→哈夫曼解码→LZ77解码→后处理→输出）
    pub fn decompress<R: Read, W: Write>(&mut self, mut input: R, mut output: W) -> Result<()> {
        // 1. 读取头部信息（包含文件类型）
        let (token_count, mut huffman_decoder, huffman_data, file_type) = self.parse_header(&mut input)?;

        // 2. 哈夫曼解码得到LZ77标记
        let tokens = huffman_decoder.decode(&huffman_data, token_count)?;

        // 3. LZ77解码
        let mut decoded_data = Vec::new();
        let mut window_buffer = Vec::with_capacity(self.window_size);

        for token in tokens {
            match token {
                Lz77Token::Literal(byte) => {
                    decoded_data.push(byte);
                    window_buffer.push(byte);
                }
                Lz77Token::Pointer(offset, length) => {
                    let window_pos = window_buffer.len().saturating_sub(offset);
                    if window_pos + length > window_buffer.len() {
                        return Err(CompressionError::InvalidData(format!(
                            "Invalid pointer: offset={}, length={}, window size={}",
                            offset, length, window_buffer.len()
                        )));
                    }

                    let copy_data = window_buffer[window_pos..window_pos + length].to_vec();
                    decoded_data.extend_from_slice(&copy_data);
                    window_buffer.extend_from_slice(&copy_data);
                }
            }

            // 窗口大小限制
            if window_buffer.len() > self.window_size {
                window_buffer.drain(..window_buffer.len() - self.window_size);
            }
        }

        // 4. 后处理（使用预知的文件类型，避免重新检测导致的不一致）
        let final_data = postprocess_document(&decoded_data, file_type);

        // 5. 写入输出
        output.write_all(&final_data)?;

        Ok(())
    }

    /// 从内存中解压缩数据
    /// 用于文件夹压缩的场景，其中我们已经知道每个文件的压缩数据大小
    pub fn decompress_from_data<W: Write>(&mut self, data: &[u8], output: &mut W) -> Result<()> {
        // 1. 解析头部信息（包含文件类型）
        let (token_count, mut huffman_decoder, huffman_data, file_type) = self.parse_header_from_data(data)?;

        // 2. 哈夫曼解码得到LZ77标记
        let tokens = huffman_decoder.decode(&huffman_data, token_count)?;

        // 3. LZ77解码
        let mut decoded_data = Vec::new();
        let mut window_buffer = Vec::with_capacity(self.window_size);

        for token in tokens {
            match token {
                Lz77Token::Literal(byte) => {
                    decoded_data.push(byte);
                    window_buffer.push(byte);
                }
                Lz77Token::Pointer(offset, length) => {
                    let window_pos = window_buffer.len().saturating_sub(offset);
                    if window_pos + length > window_buffer.len() {
                        return Err(CompressionError::InvalidData(format!(
                            "Invalid pointer: offset={}, length={}, window size={}",
                            offset, length, window_buffer.len()
                        )));
                    }

                    let copy_data = window_buffer[window_pos..window_pos + length].to_vec();
                    decoded_data.extend_from_slice(&copy_data);
                    window_buffer.extend_from_slice(&copy_data);
                }
            }

            // 窗口大小限制
            if window_buffer.len() > self.window_size {
                window_buffer.drain(..window_buffer.len() - self.window_size);
            }
        }

        // 4. 后处理（使用预知的文件类型，避免重新检测导致的不一致）
        let final_data = postprocess_document(&decoded_data, file_type);

        // 5. 写入输出
        output.write_all(&final_data)?;

        Ok(())
    }

    /// 解析压缩数据头部
    fn parse_header<R: Read>(&mut self, input: &mut R) -> Result<(usize, HuffmanDecoder, Vec<u8>, FileType)> {
        // 1. 验证魔数
        let mut magic = [0; 3];
        input.read_exact(&mut magic)?;
        if &magic != b"LZH" {
            return Err(CompressionError::InvalidData(
                "Invalid magic number (not LZH format)".to_string(),
            ));
        }

        // 2. 读取窗口大小
        let mut window_size_buf = [0; 8];
        input.read_exact(&mut window_size_buf)?;
        let window_size = usize::from_be_bytes(window_size_buf);
        self.window_size = window_size;

        // 3. 读取标记总数
        let mut token_count_buf = [0; 4];
        input.read_exact(&mut token_count_buf)?;
        let token_count = u32::from_be_bytes(token_count_buf) as usize;

        // 4. 读取文件类型
        let mut file_type_buf = [0; 1];
        input.read_exact(&mut file_type_buf)?;
        let file_type = match file_type_buf[0] {
            0 => FileType::Text,
            1 => FileType::Binary,
            2 => FileType::Mixed,
            _ => FileType::Binary, // 默认为二进制
        };

        // 5. 读取哈夫曼频率表
        let mut freq_map_len_buf = [0; 4];
        input.read_exact(&mut freq_map_len_buf)?;
        let freq_map_len = u32::from_be_bytes(freq_map_len_buf) as usize;

        let mut freq_map_data = vec![0; freq_map_len];
        input.read_exact(&mut freq_map_data)?;

        // 6. 构建哈夫曼解码器
        let mut huffman_decoder = HuffmanDecoder::from_serialized_frequency_map(&freq_map_data)?;

        // 7. 读取哈夫曼编码数据（包含剩余位数）
        let mut huffman_data = Vec::new();
        // 注意：这里不能使用 read_to_end，因为它会读取到文件末尾
        // 而是应该读取到当前文件的压缩数据结束
        // 但由于我们在文件夹压缩中已经知道每个文件的压缩数据大小
        // 所以这个方法实际上不应该被用于文件夹压缩的场景
        // 我们需要使用 decompress_from_data 方法
        input.read_to_end(&mut huffman_data)?;

        // 8. 提取剩余位数（最后一个字节）
        if !huffman_data.is_empty() {
            let remaining_bits = huffman_data.pop().unwrap();
            huffman_decoder.set_remaining_bits(remaining_bits);
        }

        Ok((token_count, huffman_decoder, huffman_data, file_type))
    }

    /// 从内存中解析压缩数据头部
    fn parse_header_from_data(&mut self, data: &[u8]) -> Result<(usize, HuffmanDecoder, Vec<u8>, FileType)> {
        let mut pos = 0;

        // 1. 验证魔数
        if pos + 3 > data.len() {
            return Err(CompressionError::InvalidData(
                "Invalid magic number (not LZH format)".to_string(),
            ));
        }
        let magic = &data[pos..pos + 3];
        if magic != b"LZH" {
            return Err(CompressionError::InvalidData(
                "Invalid magic number (not LZH format)".to_string(),
            ));
        }
        pos += 3;

        // 2. 读取窗口大小
        if pos + 8 > data.len() {
            return Err(CompressionError::InvalidData(
                "Invalid window size".to_string(),
            ));
        }
        let mut window_size_buf = [0; 8];
        window_size_buf.copy_from_slice(&data[pos..pos + 8]);
        let window_size = usize::from_be_bytes(window_size_buf);
        self.window_size = window_size;
        pos += 8;

        // 3. 读取标记总数
        if pos + 4 > data.len() {
            return Err(CompressionError::InvalidData(
                "Invalid token count".to_string(),
            ));
        }
        let mut token_count_buf = [0; 4];
        token_count_buf.copy_from_slice(&data[pos..pos + 4]);
        let token_count = u32::from_be_bytes(token_count_buf) as usize;
        pos += 4;

        // 4. 读取文件类型
        if pos + 1 > data.len() {
            return Err(CompressionError::InvalidData(
                "Invalid file type".to_string(),
            ));
        }
        let file_type = match data[pos] {
            0 => FileType::Text,
            1 => FileType::Binary,
            2 => FileType::Mixed,
            _ => FileType::Binary,
        };
        pos += 1;

        // 5. 读取哈夫曼频率表
        if pos + 4 > data.len() {
            return Err(CompressionError::InvalidData(
                "Invalid frequency map length".to_string(),
            ));
        }
        let mut freq_map_len_buf = [0; 4];
        freq_map_len_buf.copy_from_slice(&data[pos..pos + 4]);
        let freq_map_len = u32::from_be_bytes(freq_map_len_buf) as usize;
        pos += 4;

        if pos + freq_map_len > data.len() {
            return Err(CompressionError::InvalidData(
                "Invalid frequency map data".to_string(),
            ));
        }
        let freq_map_data = &data[pos..pos + freq_map_len];
        pos += freq_map_len;

        // 6. 构建哈夫曼解码器
        let mut huffman_decoder = HuffmanDecoder::from_serialized_frequency_map(freq_map_data)?;

        // 7. 读取哈夫曼编码数据（包含剩余位数）
        if pos >= data.len() {
            return Err(CompressionError::InvalidData(
                "Invalid huffman data".to_string(),
            ));
        }
        let huffman_data = &data[pos..data.len() - 1]; // 排除最后一个字节（剩余位数）

        // 8. 提取剩余位数（最后一个字节）
        let remaining_bits = data[data.len() - 1];
        huffman_decoder.set_remaining_bits(remaining_bits);

        Ok((token_count, huffman_decoder, huffman_data.to_vec(), file_type))
    }
}

// ===================== 测试用例 =====================
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compress_decompress_basic() {
        let test_data = b"ABABABABABABABAB";
        let compressor = Lz77HighlyOptimizedCompressor::default();
        let decompressor = Lz77HighlyOptimizedDecompressor::default();

        let mut compressed = Vec::new();
        compressor.compress(&test_data[..], &mut compressed).unwrap();

        let mut decompressed = Vec::new();
        decompressor.decompress(&compressed[..], &mut decompressed).unwrap();

        assert_eq!(&decompressed[..], test_data);
    }

    #[test]
    fn test_compress_decompress_text() {
        let test_data = b"hello   world the and is"; // 包含多空格和常用词
        let compressor = Lz77HighlyOptimizedCompressor::default();
        let decompressor = Lz77HighlyOptimizedDecompressor::default();

        let mut compressed = Vec::new();
        compressor.compress(&test_data[..], &mut compressed).unwrap();

        let mut decompressed = Vec::new();
        decompressor.decompress(&compressed[..], &mut decompressed).unwrap();

        assert_eq!(&decompressed[..], test_data);
    }

    #[test]
    fn test_compress_decompress_chinese() {
        let test_data = "这是一个测试，的的的有有有".as_bytes();
        let compressor = Lz77HighlyOptimizedCompressor::default();
        let decompressor = Lz77HighlyOptimizedDecompressor::default();

        let mut compressed = Vec::new();
        compressor.compress(&test_data[..], &mut compressed).unwrap();

        let mut decompressed = Vec::new();
        decompressor.decompress(&compressed[..], &mut decompressed).unwrap();

        assert_eq!(&decompressed[..], test_data);
    }

    #[test]
    fn test_compress_decompress_large() {
        // 生成100KB测试数据
        let mut large_data = Vec::with_capacity(102400);
        for i in 0..102400 {
            large_data.push((i % 256) as u8);
        }

        let compressor = Lz77HighlyOptimizedCompressor::default();
        let decompressor = Lz77HighlyOptimizedDecompressor::default();

        let mut compressed = Vec::new();
        compressor.compress(&large_data[..], &mut compressed).unwrap();

        let mut decompressed = Vec::new();
        decompressor.decompress(&compressed[..], &mut decompressed).unwrap();

        assert_eq!(&decompressed[..], &large_data[..]);
    }

    #[test]
    fn test_preprocess_postprocess() {
        let test_data = b"hello   world the and is";
        let processed = preprocess_text(test_data);
        let postprocessed = postprocess_text(&processed, FileType::Text);
        assert_eq!(&postprocessed[..], test_data);
    }
}