//! 文件夹压缩功能实现
//! 核心功能：
//! 1. 递归遍历文件夹结构
//! 2. 将所有文件添加到压缩包
//! 3. 支持进度显示
//! 4. 完善的错误处理

use crate::algorithms::lz77_highly_optimized::{Lz77HighlyOptimizedCompressor, Lz77HighlyOptimizedDecompressor};
use crate::error::{CompressionError, Result};
use std::fs::{File, read_dir, metadata};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use num_cpus;

/// 文件夹压缩选项
#[derive(Debug, Clone)]
pub struct FolderCompressionOptions {
    /// 压缩级别 (1-9)
    pub compression_level: u8,
    /// 线程数
    pub num_threads: usize,
    /// 是否显示进度
    pub show_progress: bool,
}

impl Default for FolderCompressionOptions {
    fn default() -> Self {
        Self {
            compression_level: 6,
            num_threads: num_cpus::get(),
            show_progress: true,
        }
    }
}

/// 文件夹压缩统计信息
#[derive(Debug, Default)]
pub struct FolderCompressionStats {
    /// 处理的文件数量
    pub files_processed: usize,
    /// 处理的文件夹数量
    pub folders_processed: usize,
    /// 原始总大小
    pub original_size: u64,
    /// 压缩后总大小
    pub compressed_size: u64,
    /// 压缩率
    pub compression_ratio: f64,
}

/// 文件夹压缩器
pub struct FolderCompressor {
    compressor: Lz77HighlyOptimizedCompressor,
    options: FolderCompressionOptions,
}

impl FolderCompressor {
    /// 创建新的文件夹压缩器
    pub fn new(options: FolderCompressionOptions) -> Self {
        // 根据压缩级别设置窗口大小和查找缓冲区大小
        let (window_size, lookahead_size) = match options.compression_level {
            1..=2 => (8192, 128),   // 低压缩级别，小窗口
            3..=4 => (16384, 192),  // 中低压缩级别
            5..=6 => (32768, 256),  // 中压缩级别，默认窗口
            7..=8 => (65536, 384),  // 中高压缩级别
            9 => (131072, 512),     // 高压缩级别，大窗口
            _ => (32768, 256),      // 默认窗口
        };

        Self {
            compressor: Lz77HighlyOptimizedCompressor::new(window_size, lookahead_size, options.num_threads),
            options,
        }
    }

    /// 压缩文件夹到指定输出路径
    /// 
    /// # 参数
    /// - `folder_path`: 要压缩的文件夹路径
    /// - `output_path`: 压缩包的输出路径
    /// 
    /// # 返回
    /// - `Result<FolderCompressionStats>`: 压缩统计信息或错误
    pub fn compress_folder<P: AsRef<Path>>(&self, folder_path: P, output_path: P) -> Result<FolderCompressionStats> {
        let folder_path = folder_path.as_ref();
        let output_path = output_path.as_ref();

        // 检查文件夹是否存在
        if !folder_path.exists() {
            return Err(CompressionError::InvalidData(format!("文件夹不存在: {:?}", folder_path)));
        }

        if !folder_path.is_dir() {
            return Err(CompressionError::InvalidData(format!("路径不是文件夹: {:?}", folder_path)));
        }

        // 创建输出文件
        let mut output_file = File::create(output_path)?;

        // 1. 写入文件夹压缩头部
        self.write_folder_header(&mut output_file)?;

        // 2. 收集所有文件路径
        let mut file_paths = Vec::new();
        self.collect_files(folder_path, &mut file_paths)?;

        if file_paths.is_empty() {
            return Err(CompressionError::InvalidData(format!("文件夹为空: {:?}", folder_path)));
        }

        // 3. 计算总文件大小（用于进度显示）
        let total_size = self.calculate_total_size(&file_paths)?;

        // 4. 压缩所有文件
        let stats = self.compress_files(
            folder_path,
            &file_paths,
            total_size,
            &mut output_file
        )?;

        // 5. 写入文件夹压缩尾部
        self.write_folder_footer(&mut output_file)?;

        Ok(stats)
    }

    /// 写入文件夹压缩头部
    fn write_folder_header<W: Write>(&self, output: &mut W) -> Result<()> {
        // 写入魔数（标识文件夹压缩格式）
        output.write_all(b"FOLZH")?;
        Ok(())
    }

    /// 写入文件夹压缩尾部
    fn write_folder_footer<W: Write>(&self, output: &mut W) -> Result<()> {
        // 写入结束标记
        output.write_all(b"EOF")?;
        Ok(())
    }

    /// 收集文件夹中的所有文件路径
    fn collect_files<P: AsRef<Path>>(&self, folder_path: P, file_paths: &mut Vec<PathBuf>) -> Result<()> {
        let folder_path = folder_path.as_ref();

        // 读取目录内容
        let entries = read_dir(folder_path).map_err(|e| {
            CompressionError::InvalidData(format!("无法读取目录 {:?}: {}", folder_path, e))
        })?;

        for entry in entries {
            let entry = entry.map_err(|e| {
                CompressionError::InvalidData(format!("无法读取目录项: {}", e))
            })?;

            let path = entry.path();
            let metadata = metadata(&path).map_err(|e| {
                CompressionError::InvalidData(format!("无法获取文件元数据 {:?}: {}", path, e))
            })?;

            if metadata.is_dir() {
                // 递归处理子文件夹
                self.collect_files(&path, file_paths)?;
            } else if metadata.is_file() {
                // 添加文件路径
                file_paths.push(path);
            }
        }

        Ok(())
    }

    /// 计算文件总大小
    fn calculate_total_size(&self, file_paths: &[PathBuf]) -> Result<u64> {
        let mut total_size = 0;

        for path in file_paths {
            let metadata = metadata(path).map_err(|e| {
                CompressionError::InvalidData(format!("无法获取文件元数据 {:?}: {}", path, e))
            })?;
            total_size += metadata.len();
        }

        Ok(total_size)
    }

    /// 压缩所有文件
    fn compress_files<P: AsRef<Path>, W: Write>(
        &self,
        base_folder: P,
        file_paths: &[PathBuf],
        total_size: u64,
        output: &mut W
    ) -> Result<FolderCompressionStats> {
        let base_folder = base_folder.as_ref();
        let num_files = file_paths.len();

        // 用于线程间共享的进度信息
        let processed_size = Arc::new(Mutex::new(0u64));
        let processed_files = Arc::new(Mutex::new(0usize));

        // 压缩文件
        let mut compressed_size = 0u64;

        for (index, file_path) in file_paths.iter().enumerate() {
            // 计算相对路径
            let relative_path = file_path.strip_prefix(base_folder)
                .map_err(|e| CompressionError::InvalidData(format!("无法计算相对路径: {}", e)))?;

            // 读取文件内容
            let mut file = File::open(file_path).map_err(|e| {
                CompressionError::InvalidData(format!("无法打开文件 {:?}: {}", file_path, e))
            })?;

            let file_size = file.metadata().map_err(|e| {
                CompressionError::InvalidData(format!("无法获取文件大小 {:?}: {}", file_path, e))
            })?
            .len();

            // 写入文件头信息
            // 1. 写入相对路径长度
            let relative_path_str = relative_path.to_string_lossy();
            let path_len = relative_path_str.len() as u32;
            output.write_all(&path_len.to_be_bytes())?;

            // 2. 写入相对路径
            output.write_all(relative_path_str.as_bytes())?;

            // 3. 写入文件大小
            output.write_all(&file_size.to_be_bytes())?;

            // 4. 压缩文件内容
            let mut file_compressed = Vec::new();
            self.compressor.compress(&mut file, &mut file_compressed)?;

            // 5. 写入压缩后大小
            let compressed_len = file_compressed.len() as u32;
            output.write_all(&compressed_len.to_be_bytes())?;

            // 6. 写入压缩数据
            output.write_all(&file_compressed)?;

            // 更新压缩大小
            compressed_size += compressed_len as u64;

            // 更新进度
            *processed_size.lock().unwrap() += file_size;
            *processed_files.lock().unwrap() = index + 1;

            // 显示进度
            if self.options.show_progress {
                self.show_progress(
                    *processed_files.lock().unwrap(),
                    num_files,
                    *processed_size.lock().unwrap(),
                    total_size
                );
            }
        }

        // 计算压缩率
        let compression_ratio = if total_size > 0 {
            (compressed_size as f64 / total_size as f64) * 100.0
        } else {
            0.0
        };

        // 构建统计信息
        let stats = FolderCompressionStats {
            files_processed: num_files,
            folders_processed: self.count_folders(base_folder)?,
            original_size: total_size,
            compressed_size,
            compression_ratio,
        };

        Ok(stats)
    }

    /// 统计文件夹数量
    fn count_folders<P: AsRef<Path>>(&self, folder_path: P) -> Result<usize> {
        let folder_path = folder_path.as_ref();
        let mut count = 0;

        let entries = read_dir(folder_path).map_err(|e| {
            CompressionError::InvalidData(format!("无法读取目录 {:?}: {}", folder_path, e))
        })?;

        for entry in entries {
            let entry = entry.map_err(|e| {
                CompressionError::InvalidData(format!("无法读取目录项: {}", e))
            })?;

            let path = entry.path();
            let metadata = metadata(&path).map_err(|e| {
                CompressionError::InvalidData(format!("无法获取文件元数据 {:?}: {}", path, e))
            })?;

            if metadata.is_dir() {
                count += 1;
                count += self.count_folders(&path)?;
            }
        }

        Ok(count)
    }

    /// 显示压缩进度
    fn show_progress(&self, processed_files: usize, total_files: usize, processed_size: u64, total_size: u64) {
        let file_progress = (processed_files as f64 / total_files as f64) * 100.0;
        let size_progress = (processed_size as f64 / total_size as f64) * 100.0;

        print!("\r[进度] 文件: {}/{} ({:.1}%), 大小: {:.2} MB / {:.2} MB ({:.1}%)",
            processed_files,
            total_files,
            file_progress,
            processed_size as f64 / (1024.0 * 1024.0),
            total_size as f64 / (1024.0 * 1024.0),
            size_progress
        );

        // 如果完成，输出换行
        if processed_files == total_files {
            println!();
        }
    }
}

/// 文件夹解压器
pub struct FolderDecompressor {
    decompressor: Lz77HighlyOptimizedDecompressor,
}

impl Default for FolderDecompressor {
    fn default() -> Self {
        Self {
            decompressor: Lz77HighlyOptimizedDecompressor::default(),
        }
    }
}

impl FolderDecompressor {
    /// 创建新的文件夹解压器
    pub fn new() -> Self {
        Self::default()
    }

    /// 解压文件夹到指定输出路径
    /// 
    /// # 参数
    /// - `input_path`: 压缩包的输入路径
    /// - `output_folder`: 解压的目标文件夹路径
    /// 
    /// # 返回
    /// - `Result<FolderCompressionStats>`: 解压统计信息或错误
    pub fn decompress_folder<P: AsRef<Path>>(&mut self, input_path: P, output_folder: P) -> Result<FolderCompressionStats> {
        let input_path = input_path.as_ref();
        let output_folder = output_folder.as_ref();

        // 检查输入文件是否存在
        if !input_path.exists() {
            return Err(CompressionError::InvalidData(format!("压缩文件不存在: {:?}", input_path)));
        }

        if !input_path.is_file() {
            return Err(CompressionError::InvalidData(format!("路径不是文件: {:?}", input_path)));
        }

        // 创建输出文件夹
        if !output_folder.exists() {
            std::fs::create_dir_all(output_folder).map_err(|e| {
                CompressionError::InvalidData(format!("无法创建输出文件夹 {:?}: {}", output_folder, e))
            })?;
        } else if !output_folder.is_dir() {
            return Err(CompressionError::InvalidData(format!("输出路径不是文件夹: {:?}", output_folder)));
        }

        // 打开输入文件
        let mut input_file = File::open(input_path)?;

        // 1. 验证文件夹压缩头部
        self.verify_folder_header(&mut input_file)?;

        // 2. 解压所有文件
        let stats = self.decompress_files(&mut input_file, output_folder)?;

        // 3. 验证文件夹压缩尾部
        self.verify_folder_footer(&mut input_file)?;

        Ok(stats)
    }

    /// 验证文件夹压缩头部
    fn verify_folder_header<R: Read>(&self, input: &mut R) -> Result<()> {
        // 读取魔数
        let mut magic = [0; 5];
        input.read_exact(&mut magic)?;
        if &magic != b"FOLZH" {
            return Err(CompressionError::InvalidData(
                "无效的文件夹压缩文件格式".to_string()
            ));
        }
        Ok(())
    }

    /// 验证文件夹压缩尾部
    fn verify_folder_footer<R: Read>(&self, input: &mut R) -> Result<()> {
        // 读取结束标记
        let mut eof = [0; 3];
        input.read_exact(&mut eof)?;
        if &eof != b"EOF" {
            return Err(CompressionError::InvalidData(
                "无效的文件夹压缩文件结尾".to_string()
            ));
        }
        Ok(())
    }

    /// 解压所有文件
    fn decompress_files<R: Read>(&mut self, input: &mut R, output_folder: &Path) -> Result<FolderCompressionStats> {
        let mut files_processed = 0;
        let mut folders_processed = 0;
        let mut original_size = 0u64;
        let mut compressed_size = 0u64;

        // 读取文件直到遇到 EOF 标记
        loop {
            // 尝试读取路径长度
            let mut path_len_buf = [0; 4];
            match input.read_exact(&mut path_len_buf) {
                Ok(_) => {},
                Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    // 到达文件末尾，退出循环
                    break;
                },
                Err(e) => {
                    return Err(CompressionError::InvalidData(format!("读取文件头失败: {}", e)));
                }
            }

            // 读取相对路径
            let path_len = u32::from_be_bytes(path_len_buf) as usize;
            let mut path_buf = vec![0; path_len];
            input.read_exact(&mut path_buf)?;
            let relative_path_str = String::from_utf8_lossy(&path_buf);
            let relative_path = Path::new(relative_path_str.as_ref());

            // 读取文件大小
            let mut file_size_buf = [0; 8];
            input.read_exact(&mut file_size_buf)?;
            let file_size = u64::from_be_bytes(file_size_buf);

            // 读取压缩后大小
            let mut compressed_len_buf = [0; 4];
            input.read_exact(&mut compressed_len_buf)?;
            let compressed_len = u32::from_be_bytes(compressed_len_buf) as usize;

            // 读取压缩数据
            let mut compressed_data = vec![0; compressed_len];
            input.read_exact(&mut compressed_data)?;

            // 计算输出文件路径
            let output_path = output_folder.join(relative_path);

            // 创建父文件夹
            if let Some(parent) = output_path.parent() {
                if !parent.exists() {
                    std::fs::create_dir_all(parent).map_err(|e| {
                        CompressionError::InvalidData(format!("无法创建父文件夹 {:?}: {}", parent, e))
                    })?;
                    folders_processed += 1;
                }
            }

            // 解压文件内容
            let mut decompressed_data = Vec::new();
            // 使用 decompress_from_data 方法来正确处理数据边界
            self.decompressor.decompress_from_data(&compressed_data, &mut decompressed_data)?;

            // 写入解压后的文件
            let mut output_file = File::create(&output_path).map_err(|e| {
                CompressionError::InvalidData(format!("无法创建输出文件 {:?}: {}", output_path, e))
            })?;
            output_file.write_all(&decompressed_data)?;

            // 更新统计信息
            files_processed += 1;
            original_size += file_size;
            compressed_size += compressed_len as u64;

            println!("解压文件: {:?}", relative_path);
        }

        if files_processed == 0 {
            return Err(CompressionError::InvalidData("压缩文件中没有文件".to_string()));
        }

        // 计算压缩率
        let compression_ratio = if original_size > 0 {
            (compressed_size as f64 / original_size as f64) * 100.0
        } else {
            0.0
        };

        // 构建统计信息
        let stats = FolderCompressionStats {
            files_processed,
            folders_processed,
            original_size,
            compressed_size,
            compression_ratio,
        };

        Ok(stats)
    }
}

/// 文件夹压缩功能的便捷方法
pub fn compress_folder<P: AsRef<Path>>(
    folder_path: P,
    output_path: P,
    options: Option<FolderCompressionOptions>
) -> Result<FolderCompressionStats> {
    let options = options.unwrap_or_default();
    let compressor = FolderCompressor::new(options);
    compressor.compress_folder(folder_path, output_path)
}

/// 文件夹解压功能的便捷方法
pub fn decompress_folder<P: AsRef<Path>>(
    input_path: P,
    output_folder: P
) -> Result<FolderCompressionStats> {
    let mut decompressor = FolderDecompressor::new();
    decompressor.decompress_folder(input_path, output_folder)
}
